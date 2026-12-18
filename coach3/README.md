# Coach 3.0 - Rust Port Of Coach 2.0

**Resuming or taking over:** start with [HANDOFF.md](HANDOFF.md), then the
[portable implementation goal](CLAUDE-IMPLEMENTATION-GOAL.md). Verify current
remote source and live checks; do not assume this branch is a complete port.

Version **Coach 3.0.0**, author **Sir Slice (USA)**.

## Coach 3.0.0

Coach 3.0.0 is the Rust port of released Coach 2.0.0, with pawn correction
history. The release engine is `coach2-uci`, built by
`python scripts/build_pgo.py --cpu x86-64-v3` (PGO, AVX2 PCs from about 2013
on); it reports `id name Coach3 3.0.0 (Coach2 port)`.

- Port: Coach 2.0.0's evaluation, search, clock policy and UCI behaviour,
  held to the frozen 2.0.0 outputs by the strict parity gates in CI, plus
  OpeningVariety and the user-approved draw-policy fixes.
- Pawn correction history: standard in the release build after it scored
  51.93% over 1,500 games at 10+0.1 against the port without it.
- TimeManagerV2 is present but off (`setoption name TimeManagerV2`): it
  scored 49.50% at 10+0.1 and 48.63% at 60+0.6, so it is not used.
- Measured, not a rating claim: in a 48-game check the port beat released
  Coach 2.0.0 by 39 wins, 3 losses and 6 draws, and it searches about 11
  times faster (see the ledger).

KingSafety, non-pawn correction history and ClockUse are 3.1 candidates on
their own branches, off by default. NNUE is Coach 4.0. The text below
describes the earlier native bootstrap engine (`coach`), kept for reference.

Current direction (2026-12-16): use released **Coach 2.0.0 as the functional
and strength reference** while retaining the native Rust architecture.
The port is not complete. See [COACH2-SUCCESSOR-BASELINE.md](COACH2-SUCCESSOR-BASELINE.md)
for the frozen source, gaps and parity-first work order.

This project is developed in its own folder and local Git repository. Its public
development snapshot is kept under `coach3/` on the `codex/coach-3.0` branch of
[Coach-Chess-Engine](https://github.com/sirslice71/Coach-Chess-Engine/tree/codex/coach-3.0/coach3).
The JavaScript files at that branch's repository root are the preserved 1.0.1
project, not the Rust engine. The `main` branch, Coach 2.0, Muse's queue, live
bots, and their build artifacts are not modified by this development snapshot.

The bootstrap is preserved in local commit `dde6c49`. The first speed candidate
and safe profiling/comparison/match workflow are in [MILESTONE-1.md](MILESTONE-1.md).
The isolated candidate is not strength accepted and does not replace an engine
executable that might currently be in use.

## Architecture

- Native Rust engine, one search worker, standard UCI stdin/stdout interface.
- `cozy-chess` 0.3.4 supplies the MIT-licensed bitboard/legal-move foundation:
  fancy magic attack tables by default, optional BMI2 PEXT build.
- Independently written iterative-deepening alpha-beta search, check-aware
  capture/promotion quiescence, tactical move ordering and hash-move ordering.
- Compact library-board copy/make in search, stack move buffers, reusable PV
  storage. The position wrapper supports undo using saved board snapshots.
- Conservative history- and rule-50-aware score-cache keys, mate-score
  normalization, legal root filters, repetition and basic dead-material draws.
- Small original tapered material/placement evaluation. It is not a port of
  Coach 2.0's evaluation and contains no NNUE network.
- Search runs on a thread, not a child process. Stop, readiness, quit and EOF
  are handled without an external Node runtime or orphan engine processes.

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for library attribution
and source provenance. Coach's own code is MIT licensed and AI assisted.

## Windows Build

Rust stable and the Visual Studio C++ build tools are required. Scripts find
`$HOME\.cargo\bin\cargo.exe` automatically, falling back to Cargo on PATH.
From the cloned repository root:

```powershell
Set-Location coach3
.\scripts\verify.ps1
.\scripts\build.ps1
```

The normal build is portable x86-64. Optional local CPU-optimized builds:

```powershell
.\scripts\build.ps1 -Native
.\scripts\build.ps1 -Native -Pext
```

Native binaries are specific to the build machine; do not distribute them as
generic builds. PEXT requires BMI2, independently of AVX2/AVX-512. The normal
build does not require AVX-512. These options are not claims of measured gains.
For the Coach2-port UCI engine, a profile-guided (PGO) release build gives the
same moves and is about 9 to 15 percent faster (see the ledger entry "PGO
Release Build"). It needs `rustup component add llvm-tools-preview`:

```powershell
python scripts/build_pgo.py                    # x86-64-v2, any x86-64 CPU from about 2009
python scripts/build_pgo.py --cpu x86-64-v3    # AVX2 CPUs (Intel 2013+, AMD Zen)
python scripts/build_pgo.py --cpu native --pext  # this machine only; PEXT for Intel Haswell+ or AMD Zen 3+
```

The binaries land in `target\pgo-use\release` (`coach2-uci.exe`,
`coach2-search-lab.exe`). Build scripts restore the caller's compiler flags. Rebuild the normal version
after an experiment if that is the binary you intend to use.

## Run

Import `target\release\coach.exe` into Arena/Cute Chess as a **UCI** engine.
Keep it a separate entry named Coach 3.0 development; do not replace Coach 2.0.
No Node launcher is required. On other computers, MSVC builds may require
the Microsoft Visual C++ runtime; this is not a dependency-free installer.

```powershell
.\target\release\coach.exe
```

Supported: `uci`, `isready`, `ucinewgame`, `setoption`, `position startpos`,
`position fen`, move lists, `go depth`, `go nodes`, `go movetime`, ordinary
clock arguments, `go infinite`, `go searchmoves`, `stop`, `quit`, and custom `d`.
UCI options: Hash 1..256 MB (default 32), Threads=1, Move Overhead 0..1000 ms,
Clear Hash. Actual table capacity rounds down to a power of two within Hash.
Illegal searchmoves entries are ignored; no legal listed move returns 0000.
Malformed positions are rejected transactionally and block further search until a
valid position or ucinewgame. Position metadata preserves FEN halfmove counters
above100 while Cozy's internal rule-50 counter remains capped100. `ponder` and `go mate` are
explicitly unsupported, rather than silently treated as another search mode.
Chess960, MultiPV, tablebases and multiple search threads are not implemented.

Clock allocation is deliberately basic, with separate soft/hard budgets and
periodic hard-limit checks. Remaining-clock allocation has not been tuned or
match-validated. The optional fixed-movetime reserve and its limited match
evidence are in [DEADLINE-AUDIT.md](DEADLINE-AUDIT.md). Legal fallback moves
preserve protocol safety, not a promise of zero-ms execution.

## Experimental Features and Cloud Checks

Default Cargo features are empty. `pvs`, `quiet-history`,
`throughput-experiments`, `movetime-overhead`, `lazy-ordering` and
`lazy-deferred-repair` are opt-in
experiments, not
accepted release defaults. The 56% history-candidate smoke result is encouraging
but recycles eight openings and is not an Elo or strength-acceptance proof.
See [QUIET-HISTORY-EXPERIMENT.md](QUIET-HISTORY-EXPERIMENT.md).
The independent lazy-selector design and cloud verification gates are in
[LAZY-ORDERING.md](LAZY-ORDERING.md).

The repository-root `.github/workflows/coach3-checks.yml` runs Windows correctness
checks on pushes to `codex/coach-3.0` that change this subtree or the workflow.
It verifies default settings, the PVS/history/movetime-reserve combination,
and the opt-in lazy selector against frozen and same-source controls.
It does not run tournaments, publish releases or establish speed improvements.
Workflow files are kept outside this subtree so GitHub can discover them.
Local `target/`, `artifacts/`, saved executables and machine-specific run data
are not included in the public snapshot; evidence notes describe those runs.
Historical experiment-reproduction scripts expect the local frozen binaries
named in their notes. On a fresh clone, use `scripts/verify.ps1` for the
self-contained default gate instead of those archived experiment scripts.

The optional Python tools under `tools/` analyze saved match data and require
python-chess. They are not part of the Rust engine or its Cargo dependencies.

## Tests and Benchmarks

```powershell
.\scripts\verify.ps1
.\target\release\coach.exe perft 5
.\scripts\benchmark.ps1 -Depth 5
```

`bench` verifies six reference perft counts and searches the same six
positions at fixed depth. It emits tab-separated rows containing kind, ID,
depth, nodes, milliseconds, NPS, best move and score. The wrapper saves results
under ignored `artifacts/` and prints the executable SHA256.

The initial portable/native snapshots and limitations are in
[BASELINE.md](BASELINE.md). `scripts/compare-bench.ps1` compares fingerprints
before reporting aggregate search timing; a mismatch fails the comparison.

Perft uses bulk leaf counting; **perft NPS is not search NPS**. Compare repeat
search runs using the same build, settings, positions and machine. Depth/NPS
are not directly comparable across engines; playing strength needs matches.

Tests cover reference move counts, UCI castling conversion, en passant pins,
promotion/underpromotion, make/undo and FEN/hash identity, repetition including
irrelevant EP, mate/stalemate/rule-50 precedence, score normalization, root
filters, legal PVs, time/node cancellation, and process startup/stop/quit/EOF.
No historical failure is waived or skipped in this project's own test gate.

## Next Milestones

1. Broader differential move-generation/search correctness checks and profiling.
2. Compare move ordering, history tables and cache policy independently.
3. Review Muse's final accepted 2.0.0 evidence before carrying over any ideas.
4. Match-test strength and clock handling before advertising a release.
5. Evaluate a separately trained/appropriately licensed NNUE and later threads.

Current search deliberately lacks aggressive pruning/reductions. The aim of
this milestone is a measurable, trustworthy foundation, not an inflated depth
number or a premature claim to match Stockfish.

## Ongoing Cloud Research

The [improvement ledger](IMPROVEMENT-LEDGER.md) records hypotheses, gates,
outcomes and next targets. [Deferred heap repair](DEFERRED-REPAIR.md) tests
whether avoiding an unused tail repair helps the otherwise neutral heap
experiment. It remains opt-in; no local engine or release is changed by a
cloud-only source commit.
