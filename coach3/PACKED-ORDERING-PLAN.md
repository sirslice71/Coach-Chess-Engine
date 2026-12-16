# Packed Ordering Trial

Date: 2026-12-16. Status: prospective, not implemented or measured.

## Hypothesis

The full/lazy heap trials did not establish a speed gain. Preserve eager
sorting and every existing move choice, but replace tuple-plus-Move rows with
a scalar u64 that also losslessly encodes the move. This may reduce stack
scratch/copy traffic and comparison work. It may also be neutral or slower;
do not assume fewer bytes means faster searches.

Current primary key is signed i32; history ties are bounded to[-4096,4096].
Use the high32 bits for order-preserving signed-to-unsigned primary bias,
the low32 for a fixed16-bit signed-history bias followed by15 move bits
(from6,to6,promotion3). Ordinary ordering uses history0; the constant bias
cannot change its order. Decode only validated internally encoded moves.
Do not truncate/clamp primary keys or learned scores. Assert the history
range and test boundaries so future range changes cannot silently corrupt
the key. All legal moves remain uniquely tie-broken by from/to/promotion.

Feature packed-ordering, default OFF. Keep original disabled order bodies
literally; reference-ordering retains precedence when combined. Heaps,
aspiration, evaluation cache and check-eval are OFF in primary comparisons.
No move-generation/eval/TT/clock/key/history-update or version changes.

## Correctness Gates

- Exhaustive encode/decode over square pairs and all promotion representations.
- Signed primary extremes, history limits, lexical tie/roundtrip oracles.
- Raw complete move order against independently scored original tuples, using
  fixtures plus2560 legal seeded boards, TT priorities, learned positive/
  negative/zero history, EP, underpromotions and castling/check evasions.
- Report actual std::mem size of original ordinary/history scratch arrays and
  u64 scratch; no heap allocation, unsafe or external engine code.
- All existing992 transparent exact depth/nodes/rawscore/bestmove/PV checks,
  full strict/release/profile/compatibility, literal frozen default root/q/
  eval/layout and disabled default/A/A gates. All operation counters unchanged.
- Pinned control is tested source dab9b6f222a89602cce581e7c371ceebad909625.
  Preferred control stack filter/tables/probe/batch/source, plus optional
  PVS/history/reserve. Keep cache/check-eval/aspiration/heaps OFF.
- Preserve the10 mined regression fixtures; no new match or Elo claim.

## Measurement And Decision

One standard hosted job at most60min, all normalized builds/tests complete
before serial uninstrumented timings. Fixeddepth5, one warmup/six alternating
measured repeats. Same-source/pinned pairs, ordinary disabled/A/A rebuilds,
per-position short-search and time-share diagnostics. All outcomes retained.
No default promotion, paid runner, tuning/repeating seeds or host rerolls.
If correct but neutral/slower, record and move to a different bottleneck.
