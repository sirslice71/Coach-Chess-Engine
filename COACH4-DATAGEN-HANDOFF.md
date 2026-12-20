# Datagen Handoff: Relabel Complete, Mixed Training On Hold

Only codex/coach4-datagen. Verified code 55df77ef8f3faad5392d39812a76004cdd2a1cc3, CI 50677580303, both platforms green.
No engine search/eval/default changes. No merge/tag/release or coach4/* pushes.

Requested NEW uniform-weight copy exists and is COMPLETE:
G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1
Do not rerun the relabel, delete it, overwrite it or rewrite the source.
The original run-20261220-003515-438 remains byte-identical.

Map maps/leela-raw-cp-v1.tsv has 17 odd-symmetric knots, (0,0), positive/negative
averaging at common magnitudes, linear interpolation and end-slope extrapolation,
then round/clamp2500. Provenance includes the original audit holdout model,
2000 samples, formula, source hashes and commits. ODbL notice retained.
Mate-like |raw|>=20000 or explicit White mate fields go directly to signed cap.
Uniform-weight copy uses one training row per source position; weights all 1.
Raw/Coach/labels remain White-relative; phase NPM totals N3 B3 R5 Q9 both sides.

Real relabel: full checker and independent 1000-random-source-row recomputation
passed; every source file SHA unchanged, 0 Stockfish calls. Private output
RELABEL-STATS contains bin/phase/STM mean absolute labels, mean differences,
ratio of means, cap/weight shares. SELF-CHECK saves seed/result.
TOOL-MANIFEST + EXECUTION-PROVENANCE save source/CI identity.
Do not commit any private FENs/rows/full-data statistics; only the explicitly
authorized map and provenance are public.

Muse 43: latest Python selector skips old schema/zero-game/malformed/training
copies like PS. Generator cap-share summary reads checkpoint-committed TSV
bytes only, including older resumed runs; failure guard handles unavailable
data. Saved relabel summary prints cap share and self-check.

Trainer is PREPARED ONLY. --selfplay opts into a bounded record mixer with
--selfplay-share default0.10. Original unmixed behavior remains. Mixed training
requires --sir-approved and is not resumable for this first experiment.
q1536 preset: H1536 QB128 clip0.99 WDL0.3 LR0.001 SB80 threads6.
About 800 million selfplay presentations from the small dataset means heavy
reuse/overfit risk. Sir must approve training after reviewing diagnostics.
CI only CPU-mock compiles/tests, not CUDA training. No new net exists yet.

Full cmd.exe lines in coach4/datagen/README.md and the relabel report.
Only after Sir's explicit OK: TRAIN_MIX_Q1536.cmd -SirApproved.
After training, separately RUN_MIX_NET_8s.cmd: 8+0.1, Hash16, 8moves_v3,
2000 paired starts cap, concurrency18, existing SPRT, same engine for both nets,
current G:\coach4 BEST_NET read at invocation, -NoPromote. Neither was run.

Keep training HOLD and wait for Sir. Preserve below-5%-remaining usage handoff
rule. All previously accepted N-S8, locking, STOP/ACTIVE_RUN and schema guards
remain in place.

## Completion Evidence

Verified code 55df77ef8f3faad5392d39812a76004cdd2a1cc3; Windows/Linux green:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50677580303
Full 217 default + 266 datagen Rust tests per platform, strict Clippy,
format/dependency gates, 3 CPU trainer/mixer tests and strict trainer Clippy,
6 relabel tests including 1000-row sampling/tamper detection, 2 checker tests
including latest selection, 8 audit-statistics tests, PS7 and native Windows
PowerShell 5.1 helpers, complete synthetic lifecycle/legal replay and all
offline relabel variants. No CUDA training was run by CI.

The real requested uniform relabel was performed using this run's downloaded
offline tools after verifying every file SHA against the artifact manifest.
Output:
G:\nnue-data\selfplay-relabel\run-20261220-003515-438-leela-v1
Full-output checker passed, independent 1000-row self-check passed, and every
source file SHA was unchanged. No Stockfish calls, no training, no strength
match, no promotion. Source and shared PGN were not rewritten.
Private RELABEL-STATS.txt/JSON hold all raw-bin/phase/STM metrics;
SELF-CHECK.json preserves sampling seed; TOOL-MANIFEST.json and
EXECUTION-PROVENANCE.json preserve the exact tool provenance.
No private source FENs or full-data result tables were published.
The authorized knot table/provenance alone were committed, retaining ODbL.

The output already exists; do not rerun the named relabel or overwrite it.
Use the checker command to inspect it. Training remains HOLD until Sir's OK.
Default engine, version, released tags and all other branches untouched.
