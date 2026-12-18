# CLAUDE HANDOFF REQUIRED: Codex 5-hour allowance at4%

User standing rule: pause below5%, checkpoint, make handoff visible. Goal was already paused.
Current task NOT COMPLETE. Do not present the port as verified or ready to merge.

## Completed
- codex/coach3.2-g2: PARKED.md-only commit6fc833955211e41874f73cdf873ddc48960cae66.
- codex/coach3.2-g2-pvdelay: PARKED.md-only commit139ee10f6f60e715f3b275f8f407c4c2306d488c.
- Both record G2 1500games48.8%, Elo-8.34+/-12.13 vs3.1RC at10+.1.
- Sir cancels60+.6 retest, no merge. Do not run prepared G2 SPRT overlay.
- Earlier SPRT shared template COMPLETE: clock-lead branch f948731, codeff0db817,
  CI50402249526 green; integer W-D-L release gate, frozen kits untouched.

## Current isolated port
New codex/coach4-ks-merge from exact coach4/nnue tip
cc79359679b76aed7c1307e8aa41e8b9a93ca65c.
Engine-source tip191e870268be5c65c4654a6f57370462ad2b9437.
DO NOT push coach4/nnue or touch tags/main/releases.
KS module copied from release8be187e; Cargo adds coach3-king-safety feature,
KingSafety option defaulttrue when feature built; persists through reset.
KS added after NNUE early return only. NNUE math/accumulators unchanged.
Existing Cargo defaults[] retained; explicit release-equivalent fallback build:
--features coach3-corrhist,coach4-nnue,coach3-king-safety.
PGO --nnue builder now includes KS feature. No version change.

## CI
First run50403752276 FAILED compile due overly broad extracted method anchor,
which duplicated search initialization. Fixed precisely in191e870.
Follow-up run50404152378 queued at handoff:
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50404152378
Do not infer success. Inspect it.
Workflow .github/workflows/coach4-ks-merge.yml:
full unfiltered cargo test default, coach4-nnue, coach4-nnue+KS.
It then runs coach4/ks-merge/verify.py even after tests fail, saving logs/artifact.
Parity driver builds release8be187e, frozenNNUEbase and merged source.
Checks37 native requested-depth cases plus57 depth10 (37+20STS).
Compares bestmove, score, nodes and PV at every emitted iteration.
No games are started.

## Remaining work
1. Inspect follow-up CI. Fix compile/test/parity problems; do not waive failures.
   KS-on snapshots from old2/3.0 may need intentional release31 expectations.
   Use release8be187e tests as evidence; list any old/new expectations.
2. Add KingSafety UCI persistence/toggle tests, including net-loaded invariance.
   Format actual changed Rust files and run required lint, not only compile.
3. Current net parity uses repo make_test_net.py HAND-MADE fixture, NOT trained net.
   Record this limitation. Obtain Sir's actual first trained quantised.bin if available
   and repeat same37/RC57 comparisons before claiming trained-net preservation.
   Net mentioned upstream at G:\coach4\coach4\trainer\checkpoints\coach4-768x256-40\quantised.bin
   (path is only a clue from upstream README, not verified).
4. Save raw evidence/report, full test counts and CI IDs; push ONLY codex/coach4-ks-merge.
5. Confirm coach4/nnue unchanged by our work (other session may legitimately advance it).
   No tag, release or merge. Sir/other session integrates after review.

No local builds/matches were run. All tests are hosted Actions. No rating claim verified.
