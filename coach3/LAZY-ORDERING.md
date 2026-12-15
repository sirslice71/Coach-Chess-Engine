# Lazy Move Selection Experiment

Status: opt-in experiment, disabled by default. Consult the commit's GitHub
Actions run and its diagnostic reports for executed results; this document
does not claim a speed or strength gain. No local engine is updated by a
cloud-only commit.

## Scope

Feature: `lazy-ordering`. Main search uses a fixed-capacity min-heap of cached
move keys instead of fully sorting the move list before searching. Quiescence,
legal move generation, evaluation, pruning, PVS rules, TT qualification and
clock policies are unchanged. All legal moves remain available until the
existing alpha-beta logic ends the node.

Every priority is computed once before searching descendants. The complete
existing key (tactical/TT priority, optional quiet history, from, to, promotion)
is retained. This is a total order for distinct legal moves, including
underpromotions and castling. History is not read again while popping moves.

Each emitted move is written into the original MoveList's prefix. The existing
quiet-cutoff reward/penalty routine therefore sees the same ordered prefix,
including its existing root-filter exclusions. The unselected suffix is not
used as a penalty list. Normal builds compile heap counters/timers out.

The heap adds live stack/cache state through recursive search. This can be a
regression, especially when most siblings are searched. It does not promise
fewer key calculations, fewer generated moves, fewer search nodes or a gain
from fewer comparisons. Any benefit must survive separate timing tests.

## Correctness Gates

- Empty/singleton lists, every emitted prefix, complete draining, and capacity
  256; synthetic tied primary scores still use the full move-identity key.
- Legal walks through the standing corpus, TT choices, promotions, EP and
  checks. Mutating quiet history after heap construction must not reorder it.
- Exact depth, nodes, raw score, bestmove, legal PV and complete quiet-history
  table equality with eager sorting, with/without PVS and history.
- Root restrictions (including empty), node interruptions and subsequent
  searches retaining TT state. Existing UCI cancellation, mate-distance,
  quiescence and lifecycle regressions remain enabled.
- Default-off and history-only preservation against frozen parent
  `579616f1f6462f2e9e6fba4b140752474ca586d3`, plus lazy-on versus same-source eager controls.

The workflow runs `scripts/verify.ps1`, experimental release tests and
`scripts/verify-lazy-ordering.ps1`. The latter builds its reference from the
separate pinned checkout, not local saved executables. It performs 160 exact
UCI comparisons across 20 fixtures at depths 3/4, checks raw corpus results
against profile builds, and verifies unchanged existing operation/history
counters. Reference-ordering compatibility does not require identical key-call
counts, since that diagnostic backend deliberately recomputes comparator keys.

## Evidence and Interpretation

Additional profile columns are `lazy_ordering_nodes`,
`lazy_ordering_picks`, `lazy_ordering_comparisons` and
`lazy_unselected_moves`. Unselected tails show on-demand selection was actually
exercised; they do not measure a net comparison or CPU saving.

After builds/tests finish, uninstrumented binaries run one excluded warmup and
six serial, alternating-order depth-4 corpus repeats. Each repeat must preserve
its own exact search fingerprints. The timing report records short cases,
individual totals and ratio ranges. Internal elapsed times exclude process
startup and Hash allocation.

GitHub-hosted VM timings are descriptive only, never an idle-machine speed
acceptance gate or Elo estimate. The reports explicitly set
`timingEligible=false`. The workflow uploads text/JSON/TSV reports with
seven-day retention and excludes executable files. Runner variability, small
searches and the existing limited corpus remain limitations.

No tournaments, default promotion, version bump, release or modification to
Coach 2.0/Muse/main is part of this experiment. Sync the reviewed source back
to the isolated local Rust project only after permission to use that machine.
