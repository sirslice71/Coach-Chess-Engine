# Leela Scale Audit And Muse 39 Batch

Branch codex/coach4-datagen only; N-S8 lock ordering and annotation cache retained.
Implemented audit, explicit label scaling, offline relabel and N-S8 fixes.
Verified code: d0224d674fd532bdc8e161db68f56dc7726655fa.
The 2,000-row audit is complete locally; no extra private dataset rows, samples
or fitted statistics are published. No training.

## Spread-Sampled Leela Scale Audit (Before Training)

No self-play games or training run. The standalone GPL binpack decoder indexes
BINP headers and reservoir-samples quiet, non-mate entries from up to 128 evenly
spaced chunks (about 32 samples/chunk). It matches the trainer's quiet filter
and score limit. The 2,000-position CSV remains local; it is NOT authorized for
GitHub. Only the separately authorized 4 KB/64-row test fixture is public.
SF19 uses 1 thread and Hash 16 per audit worker, WDL on, 50,000 nodes/position,
fresh newgame/hash per position. Default 4 audit workers; lower while busy.

Fit direction: x = new schema-3 label, y = Leela score. Through-zero slope
sum(x*y)/sum(x*x) is therefore a multiplier toward Leela. Also report a linear
fit/intercept/RMSE, signed median Leela/new ratios by |Leela| bucket, zero
denominator and opposite-sign counts, and saturation shares. The suggestion
uses central unsaturated pairs (|Leela|<=1000, |new|<1000), not a clipped-tail
regression. 0.9..1.1 means approximately one; suggestions never change defaults.
Different engine choices/search quality can affect the fit, not only units.

Full CMD command:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_LEELA_SCALE_AUDIT.cmd -Positions 2000 -Workers 4
```

Equivalent direct datagen mode (after building the current datagen binary):
```cmd
cd /d G:\coach4-datagen && coach3\target\release\coach4-datagen.exe --leela-scale-audit G:\nnue-data\test80-2024-01-jan-2tb7p.min-v2.v6.binpack --positions 2000
```

## Opt-In Label Scale And Offline Relabel

--label-scale / -LabelScale is explicit, default 1.0; range 0.01..100, finite.
Label = clamp(round(400 * label_scale * logit(SF expected score)), +/-1000).
The multiplier is stored in immutable policy; resuming with a different value
is refused. Old schema-3 metadata without the field means 1.0. No playing-engine
search/evaluation, trainer SCALE, or default multiplier changes automatically.

Chance-based weighting now uses sigmoid(clipped_cp/(400*label_scale)) for both
Coach and teacher, keeping its percentage-point units consistent with that
declared score calibration. Default 1.0 reproduces previous labels and weights.
One multiplier may not align every bucket: audit first, do not treat a printed
suggestion as permission to train.

Offline relabel writes a NEW training-only folder from the stored raw W/D/L,
without any Stockfish searches. It recomputes labels, duplicate weights, chance
histogram, TSV/text, checkpoint lengths and stats. Source is locked and remains
unchanged; existing outputs are never overwritten. It preserves dataset/game IDs
for PGN membership and refuses resume of the training-only copy (new generation
must use a fresh dataset with the desired factor). The original source must be
COMPLETE and pass validation. No schema-2 conversion is allowed.

A neutral-scale example that does not silently adopt an audit recommendation:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30 -LabelScale 1
```

Offline rewrite example with the neutral multiplier, after source completion:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RELABEL_LATEST.cmd -LabelScale 1
```

## Actual Private Audit And Decision

The frozen sampler/driver from 384f5867be1c16da5a1370e38115ceb283c02ec9,
green CI 50602970888, was run against Sir's January file at 2,000 positions,
50,000 SF19 nodes, 1 thread, Hash 16 and one worker. This used the packaged
Windows executables after checking their manifest SHA-256 values. The decoder
and audit driver are unchanged in the final implementation. Existing generation
was not stopped or altered. No local source checkout was rebuilt or updated.

Private CSV and JSON:
G:\nnue-data\leela-scale-audit\codex-20261220-2000-384f586
The full source SHA is Sir's supplied identity, not independently rehashed.

HOLD TRAINING: central and tail fits disagree, with strong bucket dependence
and WDL endpoint/rounding effects. The printed central multiplier is diagnostic,
not a globally validated calibration. The opt-in tools implement the requested
mechanism without silently adopting it. A scalar cannot be assumed to fix
nonlinear cross-engine target differences. Only the previously authorized
4 KB prefix and 64-row fixture remain public under their ODbL notice.

Scope: no playing-engine search/eval changes, no merge/tag/release and no pushes
outside codex/coach4-datagen. The trainer change only validates declared scale
metadata; its numerical target SCALE and defaults are unchanged.

## Verification

Verified code d0224d674fd532bdc8e161db68f56dc7726655fa:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50606067481
GREEN on Windows and Linux: full 217 default + 263 datagen tests per platform,
strict Clippy, formatting/dependency locks, standalone sampler test, frozen
64-row fixture, actual SF19 audit smoke, fit/relabel tests, source-preserving
offline relabel, scaled generation, failed-resume/new-run byte preservation,
PGN/ACTIVE_RUN lock contention, legal replay/format checks, STOP/resume/limits.
PS7 helper checks passed on both; native Windows PowerShell 5.1 also passed.
Artifacts: coach4-local-audit-tools and per-platform lifecycle evidence.
Only the separate 4 KB/64-row authorized fixture, never the private 2,000 rows,
is used/uploaded by CI. No training or strength claim.
