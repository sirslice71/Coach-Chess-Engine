# Datagen Handoff: Scale Audit Complete, Hold Training

Only codex/coach4-datagen. Verified implementation:
d0224d674fd532bdc8e161db68f56dc7726655fa.
Final documentation commit follows that verified code; no search/eval changes.

HOLD TRAINING. Sir requested an empirical January-binpack/SF19 audit, not training.
The actual 2,000-position private audit is complete. Fits vary strongly across
score ranges and saturated tails; a single multiplier is NOT validated. Results
and rows remain local and were reported privately to Sir. Public fixture
permission is STILL ONLY the original 4 KB prefix and 64 decoded rows under
ODbL v1.0. Do not commit/upload the larger CSV or its sampled FENs.

Local evidence:
G:\nnue-data\leela-scale-audit\codex-20261220-2000-384f586
Includes leela-scale-audit.csv, audit.json, sampler.log and COMPLETE.
SF19 at 50,000 nodes, 1 thread, Hash 16, one worker, fresh game/hash each position.
Used SHA-verified packaged tools from 384f586 / green CI 50602970888, whose
sampler/driver are unchanged. No local source build, self-play/strength match or
training was started. Existing generation was not interrupted.

Implemented:
- --leela-scale-audit / --positions: evenly spread chunk/reservoir sampling,
  quiet non-mate filter, SF19 WDL labels, fits/ratios/saturation, local CSV/JSON.
- --label-scale / launcher -LabelScale, default 1.0, explicitly opt-in.
  Immutable saved policy, default parity and resume checks, summary display.
- Offline relabel_schema3.py / RELABEL_LATEST.cmd writes a new training-only
  copy from stored raw W/D/L, reweights, validates, never starts Stockfish and
  never overwrites the source. Training-only copies cannot resume generation.
  Endpoint WDL does not retain the original unsaturated magnitude.
- N-S8: acquire ACTIVE_RUN lock before shared PGN lock and Dataset::open;
  losing new runs leave no skeleton and losing resumes leave files unchanged.
- N4: per-game PGN annotation cache reuses first board-position labels.
  Training labels stay fresh/ply-specific; terminal outcomes precede the cache.

Schema 2 remains refused by resume/trainer. Schema 3 uses White W/D/L expected
score, label clamp(round(400*label_scale*logit(p)), +/-1000). Default 1.0.
Trainer numerical SCALE and 0.3 result blend unchanged. Chance-gap weighting
uses the declared scale, default >10 points; previous sampling/cutoff controls,
5000 Coach nodes, 50000 teacher nodes, STOP/ACTIVE_RUN and reliable summaries
remain. Full CMD commands: coach4/datagen/README.md and scale-audit report.

Next decision belongs to Sir: investigate nonuniform mapping/rounded WDL
information loss before choosing a target transformation. Do not silently adopt
the printed central multiplier or claim that schema validation proves target
calibration. New tools are mechanisms, not an accepted calibration.

Do not disturb G:\coach4 or an ongoing generator. Update G:\coach4-datagen only
after its binary exits. No merge/tag/release or coach4/* pushes. Preserve the
below-5%-remaining five-hour usage handoff rule. Task stops after reporting.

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
