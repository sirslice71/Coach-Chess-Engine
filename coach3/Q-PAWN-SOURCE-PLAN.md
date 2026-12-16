# Batched Pawn Source Trial

Date: 2026-12-16. Status: prospective, not implemented or measured.

## Hypothesis And Fixed Treatment

Source-mask scans still call get_pawn_attacks separately for every ordinary
pawn. Replace only those geometric tests with one inverse target-attack
bitboard, using two file-masked shifts for the moving color. Intersect with
the remaining own pawns. Preserve all promotion-rank pawns and every pawn
when EP is present, exactly as before. No legality inference or new pruning:
the pinned rules library still owns legal generation and EP/pin checks.

Feature q-pawn-source depends on q-source-mask; default OFF. Preferred control
includes packed-ordering, but packed-small-scratch,aspiration,cache,check-eval,
heaps remain OFF. Exactly the same source bits, generated sequences, nodes,
scores,roots/PVs/TT/eval/clocks required. Keep original disabled source-mask
body literally, plus full disabled packed sort/root/q/eval/profile guards.

Use public MIT-library BitBoard backing-u64 and file bitboards. API research:
[cozy-chess-types source](https://github.com/analog-hors/cozy-chess/blob/master/types/src/bitboard.rs),
observed blob54d58a2d51723b28cb28157a2ad95b844ee59f92.
Pinned compilation/oracles must verify compatibility with locked cozy-chess0.3.4/
cozy-chess-types0.2.2, not assume master equals the locked release. The closed-form
pawn geometry is independently derived, not copied from another engine.

## Tests And Honest Accounting

- Both colors,all64 pawn squares x64 target squares (8192 pairs),all-files/
  edge-rank/no-target/full-target and deterministic arbitrary bitmap oracles.
  Compare the exact from-set against per-pawn get_pawn_attacks, not only a superset.
- Compare full source masks to the frozen loop implementation on2560 legal
  seeded boards, fixtures,pins,EP,both promotion colors/underpromotions/checks.
  Compare complete raw tactical move sequences to full legal generation.
- Profile q_source_attack_calls remains actual attack-API calls; add q_pawn_maps
  (actual bulk constructions) and q_pawn_origins (pawn bits covered, not API calls).
  Require old-new attack-call difference exactly equals batched origin count,
  baseline maps/origins0,and maps<=origins<=64*maps with maps<=source scans.
  Count this extra work honestly; two shifts are not zero CPU cost.
- All1072 existing exact/strict/release/profile/compatibility/frozen/default/A/A
  gates. New targeted counters and attack-call count alone may differ; source
  mask/candidate bits,callback/buffer/TT/search/eval/ordering counters identical.
- Pinned control4347da81958cfaab626491d8bd9559750e340fc1,full packed scratch.
  Raw roots/history/mate/interruption/lifecycle gates remain intact.

One standard hosted job<=60min, all normalized builds before serial timing.
Fixeddepth5, one warmup/six measured alternating rounds, same-source/pinned/
ordinary disabled/A/A and per-position short/time-share reports. Seven-day
reports only. No local/match/version/default/main/release change or tuning/
host/seed reroll. If correct but neutral/slower, retain result and move on.
