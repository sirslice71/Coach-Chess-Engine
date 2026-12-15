# Quiescence Filter Breadth Gate

Status: validation prepared; no new result assumed.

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
