# Coach 4 Datagen: Muse 37/38 Follow-Up Complete

Only branch codex/coach4-datagen. Verified code b6e218f22b91c4fa210bf542669c24c80793b0f2.
CI 50593603701 green Windows/Linux: 217 default / 254 datagen tests each,
zero failures/ignored; strict Clippy, format and locked dependencies passed.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50593603701
Native Windows PowerShell 5.1 AND PowerShell 7 helper regressions passed.
Report: coach4/results/muse37-20261219/REPORT.md (Muse 37 and 38 consolidated).

N-S6: shared-PGN lock before Dataset::open; busy/invalid archive creates no run.
L1: check all four committed file lengths before truncating any tail.
L2: check new-folder emptiness before lock creation; recheck after acquiring lock.
N-S7: latest selection skips zero-game/malformed checkpoints and prints path/counts.
L3: refused COMPLETE resume says unchanged only when metadata/checkpoint/stats
fingerprints and markers agree; actual INCOMPLETE/changed-COMPLETE errors differ.
L4: --no-weight policy refusal names the supplied flag.
N1: ctrlc termination feature enabled; real SIGTERM/SIGHUP drains tested on Linux.
Windows console-close OS deadline can preempt long drains: use STOP/Ctrl+C and
wait for COMPLETE. Manual console-window closing was NOT exercised in CI.
N4: worker-local game seen set filters duplicate training labels before Stockfish.
N6: net errors include selected/snapshot paths; COMPLETE/INCOMPLETE text already
at 421c87c and exactly 16 spacing at 7af1c2d.
S2 and S5 confirmed present, originally 7af1c2d9397e6d9a945e5cf81b9e58fb4b144d3c:
sibling-first BEST_NET/startup net SHA; every trainer input requires COMPLETE.

Previous functionality retained: saved RUN-SUMMARY.txt identical console block;
read-only CHECK_DATAGEN_RUN.cmd; STOP drain/removal; ACTIVE_RUN.txt with OS lock;
60-second progress/ETA; SF19 name/hash verification; default weighting 200 cp;
resume snapshot/policy/hash validation; persistent Zobrist dedupe; annotated PGN.
Limits stop new dispatch and drain; cap/time may overshoot. Abrupt kill or disk
failure can prevent cleanup/summary; checkpoint and journal support resume.
Shared PGN append is journal-recoverable, not physically crash-atomic.

Sir: worktree G:\coach4-datagen, data G:\nnue-data, BEST_NET at
G:\coach4\coach4\pack\BEST_NET.txt. Full cmd.exe commands in README/report.
Wait for ongoing old binary generation to exit before updating/relaunching.
No local generation/build/match/GPU training was run; no search/eval code changes.
No merge/tag/release, and no pushes to ANY coach4/* branch. Task complete; wait
for Sir. Respect usage pause/handoff rule below 5% five-hour remaining.
