# Quiescence Filter Breadth Gate

Status: passed; filter remains opt-in, not promoted.

The filter-only experiment passed 240 exact comparisons and produced a
promising hosted-runner diagnostic. See [the fixed-corpus result](QUIESCENCE-FILTER-CLOUD.md).
This follow-up broadens legality/equivalence evidence before any default change.

## Predeclared Corpus

- Seed `20261215`, 32 unique nonterminal positions.
- Uniform legal-move walks, selected independently of evaluations and candidate
  outcomes. Sort legal moves by UCI text before using a fixed xorshift sequence.
- Cycle through existing public perft roots: start position, middlegame,
  rook ending and underpromotion fixture.
- Sample at plies 3/6/11/16 to cover both sides to move. Preserve the original
  root FEN and complete UCI move history, not just the final board.
- Exclude duplicate first-four-field FEN keys, exact standard-corpus positions,
  terminal states, claimable threefold/rule50 and insufficient material.
  Generation is bounded at 128 walks; fail rather than silently reduce size.
- The seed and selection policy are fixed before candidate searches. Generator
  tests cover reproducibility, seed sensitivity including zero/max seeds,
  unique/replayable positions, history preservation, both sides and material
  scales. No engine evaluation or search guides selection.

These are independent *position-coverage* cases. Some share trajectories or
perft roots. They are not realistic opening choices, statistically independent
games, a strength holdout, a tuning set or an opening policy for matches.

## Gates

The ordinary 20-position corpus and all existing fixed-depth/profile/repeated
diagnostic gates remain unchanged. The optional `-WalkValidation` adds:

- `coach-lab compare-walks ... --depth 4|5 --seed 20261215`.
- Four preservation pairs: frozen default versus new default; frozen history
  versus new history; same-source default versus filter; same-source
  PVS/history/reserve versus that context plus filter.
- 256 additional exact depth/node/raw-score/bestmove/legal-PV comparisons,
  for 496 total including the fixed corpus at depths 3/4/5.
- Every comparison artifact includes corpus ID/seed, the full position commands
  and final FENs. The outer manifest records feature flags, binary/source hashes,
  seed and comparison count.
- Walk comparisons refuse timing eligibility and repeated samples. Inclusive
  UCI wall times may appear in raw rows but are never speed acceptance.
- Existing draw/mate, root-filter, interruption, TT/history and lifecycle
  sentinels stay enabled, with strict formatting/Clippy and all release suites.

The fixture type only gains borrowed string lifetimes so generated command
strings do not require leaks or global storage. Static fixtures and existing
public opening commands are unchanged. The UCI engine, search, evaluation,
clock management, Cargo defaults and versions are not modified.

One standard hosted runner, bounded workflow, seven-day report-only artifacts,
no matches and no local computer work. A failing gate must be diagnosed, not
waived, hidden by changing the seed or silently rebaselined.

## Gate Repairs

Initial validation source `fc9f4c30542c3d9b22f36f3801ac576ea64ffa57`
failed strict Clippy compilation before any comparison in
[run 49639530846](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49639530846).
The existing paired-opening test closure had assumed static fixture string
lifetimes. Its ID collection now owns the returned strings; the same equality,
seed sensitivity and coverage assertions are retained. No gate was waived,
no seed changed and no engine behavior was modified. Full validation is rerun.

The subsequent run [49640046448](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49640046448)
stopped on rustfmt's required two-line wrapping of that closure. Apply the
reported formatting exactly and rerun; assertions and protocol remain intact.

## Completed Result

- Tested source `1044b499cce4186b506ef4454755b8205710183d`; [run 49640551696](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49640551696) passed.
- Formatting, strict all-target Clippy, 512 test executions (80 per release
  configuration plus 32 compatibility-library tests), all 496 exact external
  comparisons and all profile/counter gates passed without exclusions.
- The 256 walk comparisons cover 32 additional positions at depths 4/5,
  all four pinned/same-source base/history preservation pairs. Complete root
  FENs, move histories and final FENs accompany each comparison artifact.
- Depth-5 fixed-corpus work was identical to the first filter run: ordering
  keys 31802267 to 5542753 base (82.57% fewer) and 13798775 to 3185061
  history (76.92% fewer). Other counters and fingerprints matched.
- Fixed-corpus shared-runner median control/candidate ratios: 1.523561 base
  (range 1.492568-1.551372), 1.443531 history (1.399826-1.455475).
  Six of six measured rounds favored the candidate in each context.
  Short searches remain 54/120 base pairs and 66/120 history pairs. Do not
  pool these timings with the first hosted run or call the change a strength gain.
- Walk UCI timings are ineligible as performance evidence; the walk corpus
  establishes added equivalence coverage, not wider timing/strength proof.
- [Artifact 16929320225](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49640551696/artifacts/16929320225): seven-day reports, no executables.
  ZIP SHA256 `08705cbaea0e7f757a25f2e08d46f358fde012c0a7c86fd731a1627987fd1946`.
- Decision: filter is a promising transparent candidate. Remain disabled by
  default; no promotion, release, local synchronization or tournament.
- Next: isolate compile-time evaluation tables and add per-position timing
  summaries so corpus domination is visible. Preserve this broader gate.
