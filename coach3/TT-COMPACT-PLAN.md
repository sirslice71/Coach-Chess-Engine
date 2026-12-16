# Compact TT Storage Trial

Date: 2026-12-16. Status: prospective investigation, not implemented/measured.

## Scope And Safety Proof First

Current entries store fullu64 key,i32 score,depth,bound,optional Move. Inspect
actual pinned-target size; hypothesis is scorei16 can reduce24->16 bytes without
changing any logical field. Preserve original reference-wide layout via a
shared generic entry representation so capacity is still calculated from the
i32 layout, NOT from the narrower entry. No more entries/larger effective Hash.

Feature tt-compact,default OFF. TT keys/context/rule50 qualification, Empty
sentinel,bounds,root handling,move/age/depth/replacement and mate translation
all unchanged. Same-source/pinned exact node/root/raw-score/PV/counter gates
must pass. No score clipping, lossy packing, board-only key reuse or new pruning.

Investigated MIT dependency validation requires<=16 pieces/color,one king,
<=8 pawns and no pawns on back ranks:
[primary validator](https://github.com/analog-hors/cozy-chess/blob/master/cozy-chess/src/board/validate.rs),
observed blobd43da97d4d8f8f6472f671fcbfa6f18481f94006.
Master is research only; pinned cozy0.3.4 must independently reject excess
material in tests before trusting this constraint.

For current frozen material/PST terms, max nonking |term|924,king60,bishop
bonus<=35 gives conservative HCE bound2*(15*924+60+35)=27910,below mate
threshold29000. Recompute this proof from all actual table entries in a
standing evaluation test, plus high promoted-material fixtures and parser
piece-count rejection. Abort/adjust design if any assumption fails; do not
clamp/rebaseline scores to fit. Mate-normalized scores for every raw[-INF,INF]
and ply0..95 fit signed16 bits (worst |32095|). Check exhaustively and roundtrip.

## Representation And Gates

- Shared entry generic over score storage; defaulti32 and opt-ini16. Checked
  encode/explicit lossless decode, no unsafe or bitfield code from other engines.
  Default representation/entry count must match frozen control, not merely target
  size. Test all Hash1..256 arithmetic without allocating hundreds ofMiB in tests.
- Preserve optional moves,fullzero/collision keys,Empty/exact/lower/upper bounds,
  extreme mate signs/distances,depth and warm/cold/clear/root filter/draw lifecycle.
- Report actual entry count,entry bytes,reference-wide bytes,table bytes in suite
  output. Keep counts/indices equal for all Hash; only memory fields may differ.
  Per-fixture repeated allocations are not simultaneous table memory totals.
- Original1072 exact/strict/release/profile/compatibility/default/A/A and literal
  root/q/eval/order/scratch/profile guards; every existing operation counter equal.
- Primary control uses full packed filter/tables/probe/batch/source,with optional
  PVS/history/reserve. Pawn-source/short-scratch/cache/aspiration/check-eval/heaps OFF.
  Pinned source5a405a27aa99dfce8f8736f6163828abeed68f3a (features as above).

One bounded60min standard hosted workflow, all normalized builds before serial
depth5 one-warmup/six alternating diagnostic timings, pinned/disabled/A/A and
per-position/short/time-share reports. No match until promising new evidence;
no local/default/version/main/release/Hash-capacity-policy change or host reroll.
If safety/layout or exactness fails, diagnose/reject without weakening gates.
