# King Capture Audit Result

Date: 2026-12-16. Status: report-only passed;6 independent opening-pair examples.

Analysis `8527e293becd1955543b89e52c3ed4a88abc0711`;
[run 49807439905](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/49807439905)
passed15+12+23 Python tests and protected-source guard, revalidated all3889
archived moves/PVs/positions/clocks and all1072 exact corpus records.
Zero engine builds/searches/games. Neutral packed match11-11-10 retained.

Frozen nonTT/nonhistory ordering model:104 roots with legal king captures,
98 where quiet moves rank first. Candidate36/1944 roots,reference62/1945.
48 king captures were actually played: this is not evidence Coach missed them.
Later TT priority may override the static rank; live order is not reconstructed.

Fixed selection found85 eligible roots across14 opening pairs and selected6:
games21/19/6/7/27/14 atplies16/25/29/29/32/33. All preserve full history and
come from different opening pairs, selected by earliest ply/game,not losses,
largest eval drop or a promising engine score. Static king-capture ranks range
4..43,with2..41 quiet moves ahead. Victims include knight,bishop,rook,pawn.

## Next Conservative Trial

Use an ordering-only king attacker rank1000,just above queen900. This retains
king as the least-preferred attacker for the same victim while preventing its
20000 nominal value from pushing captures below ordinary quiets.
Do NOT use king0 to force it ahead of same-victim queen captures; that would
add a stronger preference than this hypothesis needs. Rank1000 is fixed before
engine probes,not a parameter search. Keep material/eval king and all other
priorities unchanged. This remains an experiment,not an accepted fix.

Require equal raw minimax/depth,legal PVs and candidate roots independently
forced through pinned control; node/order changes are intentional. Preserve
all1072 original transparent checks with this feature OFF. No match unless
broad policy/performance evidence justifies it, and no default promotion.
[Prospective trial](KING-CAPTURE-ORDERING-PLAN.md).
[Full report](evidence/king-capture-audit-20261216.json).
