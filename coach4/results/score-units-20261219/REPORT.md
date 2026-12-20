# Score Units: Schema 3, Verified Before Training

**Do not train on the old raw-SF-cp self-play datasets. Start fresh.**
Branch: codex/coach4-datagen only. Base: b0753755aad2116c16dfa4e51e0456dbf84c53e5.
Verified code: a340c315856686a6b2e3a82a927c87a71e0ad803.
CI 50597912538: SUCCESS Windows/Linux.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50597912538
Final evidence commit changes documentation only. No merge/tag/release or
coach4/* pushes. Engine search/evaluation and Coach's 5000-node budget unchanged.

## Units And Sampling

- SF19 UCI_ShowWDL=true; require exact cp and W/D/L from the same info row.
  Store raw cp and White-relative W/D/L separately from the training label.
- White expected score p=(W+D/2)/1000. Label = round(400*ln(p/(1-p))), capped
  to +/-1000; p=0/1 maps to -1000/+1000. This matches the trainer's existing
  sigmoid(cp/400) score-target convention. The default 0.3 result blend is unchanged.
- Weight twice only if chance difference is STRICTLY over 10 percentage points.
  Chance = sigmoid(clamp(cp,-1000,1000)/400), for Coach and converted SF labels.
  --disagreement-wdl 10 / -DisagreementWdl 10 replaces the old cp threshold.
  Histogram: [0,5],(5,10],(10,20],(20,40],(40,100] points.
- Book plus 0-2 random legal plies; SF scores each proposed start at the teacher
  budget, rejects |raw cp|>150 or mate, counts skipped starts. Accepted start cp
  is recorded. Default teacher remains 50000 nodes, 1 thread, Hash 16 per worker.
- Chronological SF scan checks EVERY played position from the accepted start,
  including tactical/ineligible positions. First |raw cp|>=1000 or mate permanently
  closes sampling for that game. Cutoff ply/skipped counts are saved. Played moves,
  result/adjudication and complete annotated PGN continue normally.
- Schema 3 + score_units=wdl-logit-400-cap-1000-v1 required for resume and EVERY
  text trainer input, with COMPLETE/no INCOMPLETE. Old data is refused unchanged;
  no migration. Latest selection skips pre-fix schemas. Original Leela binpack
  training path remains supported. PGN comments remain raw White cp for auditing.
- STOP, ACTIVE_RUN.txt, 60-second progress/ETA, saved RUN-SUMMARY.txt, durable
  checkpoints, dedupe and PGN journal recovery remain covered by CI.

## Authorized Leela Audit

Only the authorized original 4096-byte prefix and 64 decoded rows are committed:
coach4/datagen/test-fixtures/leela-january, with adjacent NOTICE and ODbL license.
THIRD_PARTY_NOTICES.md references them. The extract remains ODbL v1.0, not MIT.
Source: test80-2024-01-jan-2tb7p.min-v2.v6.binpack.
Full-file SHA supplied by Sir (NOT independently rehashed here):
8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3.
Prefix SHA verified in CI:
94e3597c7ae6faa93e31faf5b8ca4e64d7c5ad842617013d782a4e6bbba35b29.

Standalone sfbinpack 0.6.5 decoder matches the trainer's exact dependency; CI on
both platforms reproduces the frozen 64 rows. Audit checks score orientation
for both colours and the sigmoid/logit inverse for non-saturated scores. The
extract includes mate-class scores excluded by the original trainer's filter;
endpoint probabilities are not inverted. Original Leela WDL is NOT stored in
this binpack, so this is a format/target-unit check, not proof of statistical
calibration or SF/Leela strength equivalence. Nothing else from the dataset is
committed. The GPL audit tool is isolated and not linked into the MIT engine.

## Verification

Each platform: 217 full default tests, 257 full datagen tests, zero failures or
ignored. Strict all-target Clippy, Rust formatting and dependency-lock gates
passed. PowerShell 7 helper tests pass on both platforms; native PowerShell 5.1
passes on Windows. Actual SF19 generation checks WDL totals, converted labels,
weight calculations, caps, balanced starts, cutoff ordering, legal replay and
PGN membership. Legacy schema-2 resume and trainer refusal tests pass. Existing
Ctrl+C/Break, SIGTERM/SIGHUP (Linux), STOP, ACTIVE_RUN, resume and integrity-gate
checks pass. The trainer's actual text adapter is exercised via the Rust tests;
no full CUDA trainer build or training run was performed.

Artifacts:
- Windows: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50597912538/artifacts/17354747634
- Linux: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50597912538/artifacts/17354463299

No real-net PC generation, benchmark or strength match was run. Synthetic CI
smokes prove functionality, not better data distribution or improved Elo. Sir's
next fresh generation should be checked before any training.

## Full CMD Commands

Wait for the old generator to exit before updating:
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Start a NEW schema 3 dataset (do not resume the pre-fix run):
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30
```

Validate the newest run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\CHECK_DATAGEN_RUN.cmd -Latest
```

Five-minute benchmark with the real BEST_NET:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN_BENCH.cmd
```

Resume only the latest eligible schema 3 run:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RESUME_LATEST.cmd -Minutes 30
```

Request graceful stop, then wait for COMPLETE:
```cmd
cd /d G:\coach4-datagen && for /f "usebackq delims=" %R in ("G:\nnue-data\selfplay\ACTIVE_RUN.txt") do type nul > "%R\STOP"
```
