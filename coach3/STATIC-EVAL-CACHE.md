# Exact-Identity Static-Evaluation Cache

Date: 2026-12-15. Status: preregistered next implementation, no results.

## Hypothesis and Boundary

The verified tactical-batch candidate saved predicate work and showed broad
hosted timing promise. Next ask whether repeated static HCE evaluation, not
history-qualified TT bounds, is worth caching. Add static-eval-cache, off by
default, as an independent treatment over filter/tables/probe/batch controls
both with and without PVS/history/reserve.

A cache entry is never a search bound or draw/mate result. Keep TT keys,
repetition/rule50 checks, weights, move ordering, clocks and versions unchanged.

## Exact Identity, Not Only a Hash

Use full board hash for a fixed direct-mapped index/tag, but verify exact
evaluation identity before returning any hit: the six piece bitboards, White
occupancy and side to move. These determine every input to the current HCE.
Clock/castling/EP differences do not affect that evaluator, but remain subject
to normal draw/legal/search rules outside the cache. Hash tags may conservatively
miss on irrelevant state; do not normalize them or reuse search scores.

A simulated full-key collision with different identity must miss. Test zero
tags/empty sentinels and index collisions too. No new third-party code or
dependencies and no unsafe/uninitialized storage.

Fix8192 entries before data, allocated bytes <=1MiB (record actual size).
Clear with Searcher::clear/newgame; retain between ordinary searches. Keep the
cache field absent entirely when disabled. Preserve the original absent-feature
static_eval method literally and add a frozen-source guard for it. Existing
SearchProfile layout stays unchanged.

## Honest Instrumentation

Existing evaluation_calls counts wrapper requests, not unique computations.
Keep that count identical. A separate optional evaluation profile records
fresh computations, cache hits and misses. Disabled controls derive computations
from the existing request count and report no cache hits/misses. Enabled
profiles require computations+hits=requests and misses=computations.

Only fresh computations may fall; generated moves, nodes, requests, sorting,
TT decisions, scores and legal PVs must remain identical. Signature copying,
lookups, misses and memory can make this slower; a hit count alone is not a
speed or Elo result. Do not silently resize/rerun for a favorable result.

## Predeclared Validation

- Exact evaluate(board) oracle on thousands of deterministic legal boards,
  both turns/colors, promotions, EP/rights/clock differences, forced full-key
  and index collisions, empty/zero tags, repeated queries and clear behavior.
- Root filters, mate/rule50/stalemate ordering, interruption/recovery,
  warm/cold/newgame lifecycle and independent search fingerprints.
- Full strict/release/profile/compatibility gates and 992 exact comparisons.
- Use b9530692e2a1e1cd9b7b91f5e92ac43192c43bca as tested reference; retain frozen895
  ordinary-body/layout checks separately.
- Serial uninstrumented alternating-order diagnostics only after builds,
  same-source/pinned comparisons, disabled-default preservation and A/A rebuilds,
  per-position/short-case summaries. Shared-host values are descriptive.
- No match, default promotion, version/release/main/local change.
