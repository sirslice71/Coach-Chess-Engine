# Report-Only Artifact Mining

Date: 2026-12-15. Status: completed successfully; no engine builds, searches or games.

## Purpose and Fixed Inputs

Stop adding micro-optimizations until a different evidence source is read.
Use one bounded standard hosted analysis job, no builds, engine launches,
searches, games, local work or new tuning. Keep all current features opt-in.

Read exactly these prior seven-day report-only artifacts:

- Smoke run49710474278, artifact16959864559, source
  eab389dd47082dbcc8c6b434115ae3adaf23a4ec.
- Cache run49730284642, artifact16967759775, source
  9953db87d9d3dffba8733e5d1a3df09922aac02e.

Validate archived source/feature/default/status metadata before using reports.
Use the official download-artifact action with read-only Actions permission
and built-in token; never execute anything from an artifact. Inputs exclude
binaries/staged source. Preserve input hashes and exact lineage in outputs.

## Analysis-Only Gate

If using an explicit analysis commit marker to avoid expensive verification,
a separate required job must reject any changed engine, Cargo, tests, existing
runtime script or unrelated repository file against the last fully tested
source29ce0297a7016b3366e5dcb956cc400beb59721e. Allow only this new analyzer/
its unit tests, this workflow, and Coach3 Markdown/derived evidence files.
Check ancestry. A source edit plus marker must fail, not obtain a green
untested build. Normal source commits still run the full correctness pipeline.

## Cache Profile Recovery

Read all20 rows from each of four profile files, no position selection. Check
headers, identities/fingerprints, request/computation/hit/miss partitions,
fixed allocation<=1MiB, disabled-control zero bytes, and non-target counters.
Record actual table/entry bytes and per-position cache hit fractions, separate
from the already recorded uninstrumented timing. No cache resize/rerun.

## Root Stability and Clean Losses

Re-run the existing independent smoke PGN/protocol/clock validator with pinned
chess1.11.2. Do not use the old local audit script that requires binary reads.
Capture every completed root info row with its validated position/go/reply.

Predeclare absolute CP bands25 and50. Summarize consecutive-depth transitions
separately per role, both all-depth and current-depth>=5 scopes. Separate mate,
bound and gap cases; report root-PV-first-move changes and missing PVs. These
are descriptive retry-exposure counts, not proof of aspiration-window savings,
optimality, near ties or strength.

For actionable examples, rank positive own-side CP drops>=100 in candidate
losses, with both consecutive own-turn observations at depth>=5 and absolute
CP<=1000; current game ply>=16. Exclude mate/bound cases. Keep at most one per
game, deduplicate canonical board/turn/castling/legal-EP, cap10, preserve full
validated position command/history plus FEN and game/ply/eval/depth metadata.
Do not manufacture examples if few qualify or label the older smoke current
playing-strength evidence.

## Next Decision

If scores often stay within fixed bands at deeper iterations, consider a
separate opt-in independently implemented aspiration-window experiment with
exact completed-iteration/interruption/mate gates and forced-root optimal-score
verification. Root flips do not by themselves prove tied moves or a bug.
Otherwise choose a better supported hypothesis from the mined examples.
No search/eval/time policy, version, default promotion or new match here.

## Implemented Guard and Reader

An explicit [coach3-analyze] head-commit marker selects the analysis-only job.
Its Python guard checks the exact last tested source/HEAD ancestry and a
NUL-delimited git diff with --no-renames, so a protected deletion cannot hide
as an allowed doc rename. Only the two new analysis scripts, this workflow,
Coach3 Markdown and derived evidence JSON may change. Protected-source edits
make the job fail; normal commits retain the complete correctness pipeline.

The guard needs only Python's standard library and runs before dependencies or
artifact extraction. The analysis job has read-only contents/Actions access,
a15-minute bound, no Rust setup/engine command, and seven-day JSON-only output.
Guard helpers and negative path/rename cases are tested, along with lineage,
profile accounting/memory, legal transcript integration, root band/mate/bound/
gap partitions and fixed clean-loss selection. No artifact code is imported.

The reader reuses validate_cloud_smoke.py and its existing pinned rules
dependency. It verifies the older source/feature/status lineage, compares
profile schemas and every non-target counter, records actual memory, and
hashes the selected inputs before/after read-only analysis. Full position
commands preserve history for later probes; FEN-only reprobes are insufficient.

A marker is not a successful engine-build badge: report metadata explicitly
identifies29ce0297a7016b3366e5dcb956cc400beb59721e as the unchanged tested engine,
and the older smoke/cache sources as evidence. Current playing strength or
aspiration speed is not established by this analysis.

## Completed Result

Analysis `f52fc5c89470628492da6866b091a46d8e7806a8`; [run 49742422312](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49742422312).
Guarded unchanged engine source29ce0297a7016b3366e5dcb956cc400beb59721e;
15 validator and12 mining tests passed. All3444 saved game moves were legally
revalidated; no engine build/search/game ran.

Recovered cache allocation **655360 bytes (640KiB),80 bytes per entry**,
fixed8192 entries. Requests/computations/hits/misses and every non-target
profile field matched all20 rows in both contexts. Its mixed timing outcome
is unchanged; memory/hit counts do not make it a preferred candidate.

At current depth>=5, candidate has4437 exact CP transitions,181 outside or
at the25cp boundary (4.0793%),149 at50cp (3.3581%); median absolute change0,
p90=12cp,p95=20cp. Reference4529 transitions gives3.9965%/3.0912% escapes.
Mate transitions210/216 are separate, no bound/gap or missing-PV cases.
These are correlated observations from an older32-game sample, not CIs,
guaranteed retry rates or proof of aspiration speed.

Found26 eligible clean drops; retained10 unique positions, one per loss game,
with full validated history. Largest examples: game5 (-31 ->-542cp) and
game9 (-67 ->-523cp). Different own-turn depths and opponent responses can
explain drops; no move is declared objectively wrong from those numbers.

[Complete report/lineage/input hashes](evidence/artifact-mining-20261215.json).
Next a separate opt-in aspiration trial, startdepth5,25cp half-width, one
full-window fallback and mate-center bypass. Preserve inactive lower-depth
fingerprints and independently verify all active policy scores/optimal roots.
No default promotion, new match or code change is claimed by this report.
