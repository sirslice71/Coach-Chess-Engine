# Legal King Capture Ordering Trial

Date: 2026-12-16. Status: prospective implementation, no search result yet.

## Fixed Hypothesis And Scope

The archived audit found6 distinct opening-pair examples of nonTT legal king
captures ranked behind quiets;98 such roots overall,not proof of bad moves.
Feature king-capture-ordering,default OFF. In ordering_key only,replace the
king attacker penalty20000 with1000 (queen900+100). Keep same-victim king LVA
last,all captures above ordinary quiets,TT bonus and promotion/victim/tie rules
unchanged. Material/eval piece_value(King),legal generation,TT/clocks/pruning,
version/defaults and all nonking keys unchanged. No tuning0/600/etc after results.

Preserve original disabled ordering_key/priority formulas literally. Golden
reference tests must establish exact19000 primary-key delta for legal king
captures (with/withoutTT),and equality for every other legal move. Test2560
legal boards plus both-color king captures,EP/promotions/castling and learned
quiet-history/TT priority. This changes tree order,not legal choices or eval.

## Independent Gates

Primary full packed stack,with andwithout PVS/history/reserve; all secondary
pawn/short-scratch/compactTT/aspiration/cache/check-eval/heaps OFF. Pinned source
620216d0b14b83e98c08e9fe742ebf6badc3bb13.

Keep all1072 original transparent/strict/profile/compatibility/frozen/default/
A/A gates with king feature OFF. Prepare4 king binaries/tests/lint first
(candidate/profile for2 contexts),then full existing pipeline and finally
new policy checks/timings with no more builds.

Add10 king fixtures:6 frozen audit full-history positions plus4 symmetric
purpose-built rook/queen captures. Do not add to legacy20 corpus. Validate
replay/finalFENs/legal king captures. Add lab exact/policy commands and raw
king suite/profile modes without changing legacy/UCI defaults.

New exact control preservation:160 standard cases (depths3..6,two contexts)
plus40 king cases (depths4/6,two contexts)=200.
New active policy cases,all candidate bestmoves reference-forced at the SAME
depth through pinned old priority:
80 standard (depths4/6),64 legal walks (depth5,seed20261215),
40 prior mined (depths5/6),80 king (depths3..6),two contexts throughout.
264 policy+200 exact+1072 original=1536 lab checks,not independent samples.
Require depth/score equality and legal PVs; active nodes/roots/PVs may differ
only if candidate root also scores optimally when forced in pinned control.

Raw numeric score equality (not just UCI mate rounding):80 standard+80 king
against same-source disabled controls;80 standard+40 king profile/plain
fingerprints. Pinned wire-score/forced-root gates are independent cross-checks.
Terminal/mate-distance/draw-history/root-filter/interruption/TT lifecycle
sentinels remain. No waivers/rebaseline for a policy disagreement.

## Measurement And Decision

One standard60min cloud job,serial normalized builds and no post-build Cargo.
Six timing pairs (same-source,pinned,disabled-preservation in each context),
fixed standarddepth6,one warmup/six alternating measured rounds. Include
per-position short/time-share reports. Add prospective king-corpus timings
as diagnostic secondary data,not a substitute for broad standard results.

Do not promote or run a match just because selected king positions improve:
raw-score/optimal-root gates and broad standard outcome must support it.
Retain regressions,shared-host variation/controls,reused evidence limitations.
No local/version/default/main/release or margin/seed/host/rank-value reroll.
