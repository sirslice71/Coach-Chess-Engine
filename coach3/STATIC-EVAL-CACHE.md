# Exact-Identity Static-Evaluation Cache

Date: 2026-12-15. Status: correct, but not supported as a broad generic speed improvement; keep disabled.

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

## Implemented Sentinel Coverage

Safe fixed-capacity Vec storage with an Option identity sentinel, no new
dependencies. Direct tests cover2560 legal walk boards, fixtures, turn/color,
quiet/capture promotions, EP/castling/clock variations, forced zero/full-key/
index collisions and complete clear. Wrapper tests exercise repeated requests,
newgame clear and warm/cold search accounting; existing lifecycle/mate/draw/
root/interruption tests remain in every feature-specific release suite.

The original disabled static_eval body is unchanged and checked literally
against frozen895, alongside the old quiescence/profile-layout guard.
EvaluationProfile storage exists only with both cache and profiling enabled;
disabled controls derive computations from the original request counter.

The separate cache allocation is additional to the existing TT Hash budget,
bounded below1MiB, and exported as eval_cache_bytes. This is not a claim that
total engine memory equals Hash. Exported eval_computations/cache_hits/
cache_misses must satisfy request partitions; only computations and the
explicit new cache-activity counters may differ between candidate/control.
Actual entry/table bytes will be recorded from the completed build, not
assumed from an ABI estimate.

## Completed Result

Source `9953db87d9d3dffba8733e5d1a3df09922aac02e`; [run 49730284642](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49730284642).
661 engine test executions, all992 exact comparisons, strict/profile/
compatibility/partition and literal frozen evaluator/quiescence/layout guards
passed. No failed preliminary run, no match, resize or default promotion.

Fresh computations fell2296027 ->1562322 (31.9554%) base and1145231 ->755756
(34.0084%) history; requests, fingerprints and all non-target work matched.
Cache hits are733705 /389475 by the verified request partitions. The fixed8192
allocation stayed<=1MiB and is exported as actual eval_cache_bytes in raw TSVs.

Same-source hosted median ratios only1.009000 /1.005421 with ranges crossing1;
positions mixed. Among non-short cases, **6/11 base and7/9 history were slower**.
Kiwipete improved about2.7% /2.4% and contributes48.6% /53.6% of totals. Thus a
positive corpus median is not a broad improvement. Pinned ratios1.011817 /
1.012546 do not fix that problem or justify acceptance.

[Complete derived evidence](evidence/static-eval-cache-20261215.json) retains
all eight contexts, repetitions and per-position outcomes. Keep cache out of
the preferred stack; no favorable-size/seed/host rerun or match. Correctness
and less HCE work alone do not justify its copying/lookups/memory costs.

Next use cache-OFF batch controls to test conservative tactical source masks
before the legal generator, keeping all legal-existence/check-evasion paths.
