# Muse 39: Preflight Lock And In-Game PGN Cache

Branch codex/coach4-datagen; base 4728ac64997da217bd8f5a07d02bd1f5d9bdd99f.
No search/eval changes, merge/tag/release or coach4/* pushes. Schema 3 and its
training-label semantics remain unchanged; existing licensed fixtures unchanged.

N-S8: ACTIVE_RUN lock acquisition is separated from publication and moved before
Dataset::open and shared-PGN acquisition. This prevents both skeleton creation
and completed-resume marker/summary mutation on ACTIVE_RUN contention. The lock
stays held through cleanup; only a successfully published owner removes the
pointer. Publication remains at DATAGEN_READY.

N4: per-game PGN cache uses first computed board-position labels. Start-gate and
chronological labels prime it, later annotations populate it. Actual training
labels remain clock/ply-specific. Terminal results take priority; failed queries
are not cached. Real knight-cycle tests verify repeated-position hits, distinct
positions and new-game cache reset.

Full-binary contention smoke checks a losing new run creates no directory and a
losing resume leaves every completed dataset file byte-identical (including
COMPLETE and RUN-SUMMARY). Shared-PGN contention is independently exercised with
a different ACTIVE_RUN parent. Owned failure summaries remain covered separately.
Verified implementation: d0224d674fd532bdc8e161db68f56dc7726655fa.
CI evidence is recorded in the adjacent scale-audit report/checks.json. No local
self-play generation, strength match, training or engine build was run. A separate
read-only source-data SF19 scale audit was run locally, as requested.

## ACTIVE_RUN Preflight And PGN Label Reuse

The ACTIVE_RUN OS lock is now acquired BEFORE Dataset::open, like the shared
PGN lock. Acquisition does not publish a path or create a run folder; the path
is still published only at DATAGEN_READY. A losing new run leaves no skeleton;
a refused resume preserves all existing files, COMPLETE and RUN-SUMMARY.txt.
Unpublished lock cleanup never removes another/stale pointer.

Within one game, PGN annotation reuses the first computed SF label for a board
position (pieces, side to move, castling and en-passant identity). This cache
is primed by accepted-start and chronological labels and is discarded after
the game. CP, WDL and mate fields are reused together; failed queries never
populate it. A cached annotation is an earlier position estimate, not a fresh
halfmove-clock-sensitive evaluation. Terminal mate/stalemate/rule-draw values
are resolved before the cache. Training labels and the chronological sampling
cutoff remain ply-specific and are NEVER replaced by this annotation cache.

After any active generator exits, update from any Command Prompt:
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Start a new schema 3 run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30
```

Validate the latest run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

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
