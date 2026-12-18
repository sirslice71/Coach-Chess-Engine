# Exact-mate PV cache: diagnostic candidate, not the parked G2 pack

Branch codex/coach3.2-g2-pvdelay only; no rebase, tags, releases or parked G2 changes.
Prior raw-cutoff relaxation corrhist-mateguard-pvdelay stays REJECTED.
New opt-in feature corrhist-mateguard-matepv implies G2 medium; all default features unchanged.

Evidence run50385346095: with KS ON, Hash16, hist-g11_9 depth11 root score-99986 (mate-7), TT path first switches at ply6 to Upper-99982 after exact-mate entries were overwritten by non-exact bound entries in the same iteration. At depth13 an exact mate PV entry from depth11 is evicted by a different-key collision, ending the printed line at ply4. No mate-band arithmetic overflow was found. Original KS-OFF Hash64 score delay11vs12 is a different heuristic-path effect, not a later complete PV (G2 complete12, pawn incomplete through13).

Hypothesis: preserve exact-mate entries in a small separate reconstruction-only cache; do NOT alter replacement policy, search probes, pruning, scores, root ordering or chosen moves.
Bounded4096 entries, lazy allocation only when an exact-mate entry with a move is stored, cleared at root start and table reset. Cache collisions simply fall back.
Use a cached chain only when the existing PV is incomplete, every entry has the matching mate-distance score, every move is legal, the first move equals the chosen bestmove, and the line actually ends in the correct winner's checkmate at exactly the reported ply distance without passing a rule draw/repetition. Otherwise leave existing PV unchanged.
This is display/reconstruction evidence, not a forced-mate proof or strength claim. It does not promise to remove the original KS-OFF mate-score delay.

Gate before any suggestion: micro target Hash16/32/64 KS ON and Hash64 KS OFF plus raw37; NO changes to bestmove/score/nodes/depth/root/stat fields; no loss of an existing complete PV. Then full unfiltered cargo suites/lint, exact G2-off RC parity, unchanged frozen100 method and37 mate-delay depth sweep. Record time change %, cache memory overhead and any remaining miss. No matches/default promotion.
