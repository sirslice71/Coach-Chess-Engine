# Preregistered PV-delay counterfactual

Base 50aea558c74560b6fa96ae2e71fc62adb20cc5dc; branch codex/coach3.2-g2-pvdelay only.
No replacement of the parked G2 pack, no defaults, games, release or protected-branch changes.

Reproduction run50361022525 (source588b7b2) shows KS-on G2 exactly equals correction-off through requested depth13, while pawn-only first has a mate-class score at depth13 (incomplete PV). Thus this is not simply a guard failing to fire. Muse's depth11/12 result used KS OFF; our fixed RC has KS ON. Report score and legal mating PV separately.

One counterfactual only: feature corrhist-mateguard-pvdelay (off by default), layered on medium.
Keep material<=1500 rollback unchanged; relax raw cutoff from1500 to89936 (90000 mate threshold minus maximum pawn correction64).
Rationale: retain low-material conversion protection, but let learned bounded finite corrections work in material-rich losing positions. Keep raw values that could be shifted into the mate band uncorrected. No FEN, move or depth special case; no learning/search/PV reconstruction change.
This is a candidate hypothesis, not an accepted fix. Reject as a solution to this task if target's first mate-score/PV event is not cleared, or new delays appear.

Frozen100 fixtures unchanged SHA54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8, original method: fresh lab/Search32MB per requested depth1..16, stop after both first reference-sign mate score and complete legal expected-winner mating PV. KS ON for all four variants off/pawn/G2/candidate.
37 corpus: fresh UCI session Hash64, ucinewgame+ClearHash, OVfalse, requested depths1..12, full legal PV replay (not Muse's truncated10-ply output); do not label absent mate at depth12 a miss through16. Target additional sweep through16.
Node counts deterministic; single paired timing per corpus descriptive only, plus four alternating target d13 repeats for percentage time comparison.
Gate: G2 OFF default must still match RCdca6839 on full raw37 and RC57 plus current full clock/UCI packs, using existing parity.py. Full unfiltered cargo tests and lint default/medium/candidate.
