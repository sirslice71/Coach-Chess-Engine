# Coach 4 Optional Histories: Checked Candidate

Base coach4/nnue: d37a90f479189b0f6a795d18609256de130cf745.
Tested engine code: ee8fb1dfd8c73341b07d8036fe30fbd0a5482fb0.
[Windows and Linux CI, both green](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50720046962).

Only codex/coach4-history was pushed. No other branch, default, version,
tag, release, training job or match was changed or started. These options
remain independent, strict true/false UCI checks, both default OFF.

## Bench

Frozen first 10 search37 positions at depth 10, four alternating repeats,
single-threaded, Hash 16, released 1536-wide QB128 net (SHA a7109845...e43d99),
Rust 1.100.1, x86-64-v3, release without PGO. Table shows median wall NPS.
The node counter is the existing UCI MAIN-node counter; quiescence leaf
nodes are excluded. Timing covers go-to-bestmove including pipe/reader
overhead, not setup. See JSON for every repeat, timing range and exact hashes.

| Mode | Nodes, same on both platforms | Linux NPS | Windows NPS |
| --- | ---: | ---: | ---: |
| Frozen base | 3,592,857 | 925,317 | 671,274 |
| Both off | 3,592,857 | 965,112 | 665,425 |
| Capture only | 3,574,417 | 961,169 | 653,015 |
| Continuation only | 3,441,773 | 941,687 | 637,488 |
| Both on | 3,429,591 | 945,651 | 632,592 |

Each mode repeated with identical nodes, scores, PVs and bestmoves in all four
runs. Capture-only changed 0/10 bestmoves; continuation and both changed 2/10.
Lower nodes at a fixed depth do NOT establish stronger play. Linux and Windows
run on different CI hosts; their NPS figures are not a cross-platform speed
claim. No constants were selected based on these timings, and no tuning was run.

## Off Parity And Tests

Per platform, all 188 comparisons matched the exact base:
37 native-depth + RC57 depth-10, each with HCE fallback and the released net.
Bestmove, score, depth, bound, nodes and legal PV were compared. Removing only
the two new advertisement lines leaves the UCI header byte-identical too.
Both-off bench nodes: 3,592,857, exactly the frozen base.

Full unfiltered release test suites and strict Clippy passed in default,
default+coach4-nnue, plain coach2-search and NNUE-only builds. New histories
also passed with debug assertions; verify.ps1's no-default Clippy/release-test
components passed. Match-runner components were not invoked, per instruction.
Ten new unit tests cover gravity, colour/victim separation, en passant,
promotions, 1/2-ply contexts, null barriers, siblings, LMR direction/bounds,
capture precedence/TT, mixed tie total ordering, quiet scoring, UCI validation,
independence, persistence and returning safely to the off state.

## Scope And Reproduction

Capture history only breaks primary capture-score ties, after SEE/MVV-LVA;
it does not change those heuristics or cross forcing/priority/quiet buckets.
Both new histories use the existing quiet gravity scale and cutoff reward/
searched-move malus policy. Continuation sums enter quiet scores and adjust
existing LMR by at most one ply. Tables reset each search like quiet history;
new memory is allocated only when its option is enabled.

The prior UCI replay used find_uci+make inside apply_uci. It still performs that
same validation/make, with a small real-game context record between them;
this handles enabling continuation after position. Nulls never become real
contexts; promotions use the promoted predecessor, and captures use the moving
piece in their current key. Search root ties and qsearch maintain the path.

The additional STS20 fixture is read from frozen v3.1.0 in a separate checkout;
the comparison engine remains d37a90f. The public v4.0.0 executable and embedded
net resource are both checked against their published SHA-256. No net weights,
extra EPDs, private data or binaries are committed.

The workflow is the reproduction recipe; raw search logs/JSON are its CI
artifacts. linux.json and windows.json retain per-repeat measurements.
The final report-only commit deliberately skips redundant CI; engine/source
files are unchanged from the tested engine code hash above.
