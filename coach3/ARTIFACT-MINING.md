# Report-Only Artifact Mining

Date: 2026-12-15. Status: preregistered next implementation; no mining result.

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
