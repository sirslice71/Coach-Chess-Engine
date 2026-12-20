# Muse 37/38 Reliability Follow-Up

Base 1a22458c0489ae0e42427f391f679e7c78e5b70c; codex/coach4-datagen only.
No merge/tag/release, no coach4/* pushes, no engine search/eval changes.

| Item | Change / existing evidence |
|---|---|
| N-S6 | Shared PGN writer lock acquired before Dataset::open; refused second writer creates no dataset |
| L1 | All four file lengths checked before any tail truncation; short scores/games/Zobrist regression checks every file unchanged |
| L2 | Empty-folder check before creating .datagen.lock; repeated after locking to protect concurrent creators |
| N1 | Pinned ctrlc 3.4.7 termination feature; real SIGTERM/SIGHUP drain smokes on Linux; Windows Ctrl+Break remains tested |
| N4 | Local per-game seen set checked before training relabel calls; duplicate skip counts retained |
| N6 | COMPLETE/INCOMPLETE text already fixed at 421c87c; exactly 16 already at 7af1c2d; selected/snapshot paths added to net errors |
| S2 | Already at 7af1c2d: sibling-first BEST_NET and startup net SHA |
| S5 | Already at 7af1c2d: COMPLETE and no INCOMPLETE for every text input |
| N-S7 | Latest selection skips zero-game/malformed checkpoints and prints selected folder/counts |
| L3 | Refused complete resume diagnostic uses metadata/checkpoint/stats fingerprints; genuine INCOMPLETE errors remain distinct |
| L4 | Resume mismatch names --no-weight when that is the actual flag |

Tests add busy-PGN refusal with absent target folder; owned-run late failure
summary; refused short-file resume without partial truncation; refused nonempty
new run without lock creation; local dedupe before label calls; invalid net path.
Verified code: b6e218f22b91c4fa210bf542669c24c80793b0f2.
CI 50593603701: SUCCESS on Windows and Linux.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50593603701

Per platform: 217 full default tests and 254 full datagen tests, zero failed or
ignored; strict all-target Clippy, formatting and locked dependencies passed.
Launcher helper tests passed under PowerShell 7 on both platforms AND native
Windows PowerShell 5.1. Completed real SF19 self-play/lifecycle/PGN/validator
checks, busy shared-PGN rejection with absent requested output, zero-game
selection guard, actual signal draining (Linux SIGINT/SIGTERM/SIGHUP, Windows
Ctrl+Break), owned-run INCOMPLETE summary and unchanged completed-resume checks.

Artifacts:
- Windows: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50593603701/artifacts/17352674351
- Linux: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50593603701/artifacts/17353335016

S2 and S5 remain present in this verified head, originally introduced at
7af1c2d9397e6d9a945e5cf81b9e58fb4b144d3c.
The final evidence commit changes documentation only; this code is exactly what CI tested. No local generation, build, match or GPU training run.

## Muse 37 Reliability Follow-Up

The shared PGN is locked before creating or reopening the dataset, so a refused
second writer leaves no new INCOMPLETE run. New-run emptiness is checked before
creating .datagen.lock and rechecked under the lock. Resume validates all four
committed file lengths before truncating any crash tail.
Worker-local seen keys prevent repeated training samples being relabelled.
PGN diagnostics still annotate every ply independently of training selection.

ctrlc's termination feature is enabled: SIGTERM and SIGHUP use the same graceful
drain as Ctrl+C (the existing stop_reason remains ctrl-c for these signals).
Windows console-close handling is subject to the operating system's short
timeout: do NOT assume a long game/label/PGN drain can finish after closing the
window. Use STOP or Ctrl+C and wait for COMPLETE before closing it.
Microsoft documents a usual five-second CTRL_CLOSE_EVENT limit:
https://learn.microsoft.com/en-us/windows/console/handlerroutine
CI tests real SIGTERM/SIGHUP on Linux and Ctrl+Break on Windows, not manual
console-window closing. Forced termination/power loss still needs resume.

S2 and S5 were already introduced at 7af1c2d: BEST_NET resolves beside its file
first and startup prints the net SHA; every text-training input requires
COMPLETE beside it and no INCOMPLETE. Status text COMPLETE/INCOMPLETE was already
fixed at 421c87c, and "exactly 16" spacing at 7af1c2d.
Bad-net errors now identify both selected and snapshot paths where applicable.

Only after the current generation exits, update from any Command Prompt:
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Start a new 30-minute run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30
```

Check the latest checkpointed run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

Resume the latest dataset for another 30 minutes:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RESUME_LATEST.cmd -Minutes 30
```

## Muse 38 Follow-Up

RESUME_LATEST skips checkpoints with zero finished games (including old N-S6
skeletons), malformed/missing counts, or negative positions. Before launching it
prints the chosen folder plus finished-game and unique-position counts.
Explicit -Resume remains available for deliberately recovering a zero-game run.
A refused completed resume reports that it was refused and remains unchanged,
only when metadata/checkpoint/stats fingerprints and COMPLETE markers confirm
that claim; genuine incomplete errors keep the INCOMPLETE diagnostic.
A --no-weight policy mismatch now names --no-weight, not its normalized key.
