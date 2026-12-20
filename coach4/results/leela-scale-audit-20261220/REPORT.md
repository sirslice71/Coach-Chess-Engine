# Leela Scale Audit And Muse 39 Batch

Branch codex/coach4-datagen only; N-S8 lock ordering and annotation cache retained.
Audit implementation and CI verification in progress. The 2,000-row CSV stays
local; no extra private dataset rows or samples are committed. No training.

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
