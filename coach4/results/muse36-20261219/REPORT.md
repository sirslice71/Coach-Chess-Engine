# Muse 36 Should-Fix Follow-Up

Branch: codex/coach4-datagen, atop verified code 20959ea and report cbe0cb6.
No merge, tag, release or writes to any coach4/* branch.

| Item | Status at start | Follow-up |
|---|---|---|
| S1 | Already fixed in store.rs at 20959ea | Regression: refused new run keeps COMPLETE and does not create INCOMPLETE |
| S2 | Not fixed | Resolve beside BEST_NET.txt first; print loaded net SHA-256 before games |
| S3 | Not fixed | Launcher and bench default weighting ON at 200 cp; -NoWeight disables it; resume inherits saved policy |
| S4 | Partly fixed: launcher already printed identity/SHA | Rust prints both before games; automatic discovery refuses multiple matches unless -Stockfish is explicit |
| S5 | Not fixed | Trainer requires COMPLETE and rejects INCOMPLETE beside every input, before staging any data |
| N3 | Not fixed | Spacing corrected; all ready-to-run documentation uses full cmd.exe commands |

New helpers include resume latest, copy book without overwrite, and train latest
completed dataset. Helper regressions cover weighting, inheritance, teacher ambiguity,
dataset selection and book preservation. Rust regressions cover S1/S2/S5/explicit
no-weight handling. Integration checks require startup hashes before DATAGEN_READY.

Verified code: 7af1c2d9397e6d9a945e5cf81b9e58fb4b144d3c.
CI 50575752145: SUCCESS on Windows and Linux.
https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50575752145

On EACH platform: 217 full default tests and 245 full datagen tests, zero failed
or ignored; strict all-target Clippy, formatting and locked dependencies passed.
Launcher helper tests passed under pwsh on both platforms. Actual game generation,
SF19 startup identity/hash checks, legal replay, timed/position stops, Ctrl+C drain,
resume, dedupe and shared PGN parsing all passed. No engine search/evaluation or
playing defaults changed. The CUDA trainer itself was not built/run; its real
text adapter is compiled and exercised by the datagen tests.

Artifacts:
- Windows: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50575752145/artifacts/17345164562
- Linux: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50575752145/artifacts/17345194417

This final evidence commit changes reports only; the code above is exactly what CI tested.
No real-net PC benchmark or GPU/CUDA training has been run here.

## Ready-To-Run CMD Commands

Use Command Prompt (cmd.exe). The CMD wrappers invoke PowerShell internally;
do not paste PowerShell pipelines into CMD. Defaults: 18 workers, current real
BEST_NET, Stockfish 19, 5000 Coach nodes, 50000 teacher nodes, Hash 16,
disagreement weighting ON at 200 cp, and the shared annotated PGN.

Update the existing separate worktree (does not switch or modify G:\coach4):
```cmd
cd /d G:\coach4-datagen && git pull --ff-only origin codex/coach4-datagen
```

Copy the opening book once (preserves an existing destination):
```cmd
cd /d G:\coach4-datagen && coach4\pack\COPY_DATAGEN_BOOK.cmd
```

Five-minute active-window benchmark using the real BEST_NET and 18 workers:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN_BENCH.cmd
```

Thirty-minute generation, or 1000000 cumulative unique positions:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30 -MaxPositions 1000000
```

Resume the latest checkpointed dataset for another 30 minutes, same total cap:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RESUME_LATEST.cmd -Minutes 30 -MaxPositions 1000000
```

New run without disagreement duplication:
```cmd
cd /d G:\coach4-datagen && coach4\pack\RUN_DATAGEN.cmd -Minutes 30 -NoWeight
```

Defaults use G:\nnue-data, BEST_NET at G:\coach4\coach4\pack\BEST_NET.txt,
and PGN at G:\nnue-data\selfplay\coach-selfplay.pgn. The book helper searches
the data directory, Downloads, the separate pack and the original BEST_NET pack.
Resume inherits saved weights and threshold unless explicitly supplied; incompatible
explicit changes are rejected. Changing BEST_NET bytes also refuses resume.
Limits and worker count may change. No limits means 1000 new games; timed runs
have no implicit game cap. In-flight work may exceed the requested limit.
