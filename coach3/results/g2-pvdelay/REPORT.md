# G2 PV Delay: A PV-Only Candidate, Not A Search-Strength Change

**Bottom line:** the parked G2 pack compares G2 with the 3.1.0 playing engine correctly. A new opt-in PV-only candidate repairs hist-g11_9's incomplete printed mate line under the pack's KS-ON/Hash 16 settings without changing its chosen move, score, nodes or search. It also improves an independent fixture. The original KS-OFF/Hash 64 mate-SCORE delay11->12 remains; this candidate does not claim to fix it. No pack/default/tag/release/merge change.

Branch codex/coach3.2-g2-pvdelay, originally from50aea558c74560b6fa96ae2e71fc62adb20cc5dc.
Verified runtime source:3eae3ea94be410c0daab0d9067cda2be3dd7bbc7.
[Final full gate50388225368](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50388225368): SUCCESS.

## 1. Parked Pack Versus Released3.1.0

This is playing-code equivalence, **not literal release ancestry**:50aea55 and release8be187e branch from common RC dca6839. No rebase performed.
All 32 Rust source files compared: 30 byte-identical; search.rs equals release exactly after removing only the G2 hook and tests; corrhist.rs has the exact released file as prefix plus the G2 guard/tests.
Other differences: own package version 3.0.0 vs 3.1.0 in Cargo.toml/lock, and build_pgo's optional G2 feature/output directory. Dependencies, playing defaults, clock/eval/search and ordinary PGO recipe are otherwise unchanged. See pack-release-source-proof.json.

Stronger actual-Windows-binary proof, [50382941822](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50382941822):
- Downloaded actual parked10s pack from50355775234 and published Coach-3.1.0.exe.
- Verified both executable hashes against their frozen records.
- Actual packed control versus published EXE: all 37 search positions at their original depths, plus RC57 at depth10, Hash 16, KStrue, TMV2false, OpeningVarietyfalse.
- Complete stdout identical except ONLY the UCI id-name version line (3.0.0 vs 3.1.0). Bestmoves, scores, nodes, PVs, options and all other lines unchanged.
- Packed control SHA146313de7adb99037c2e81c3d2b5404f87e450512c1f3f5c6615f59ba2d2f724.
- Published EXE SHA9eb1da2811f8ffdd76062dda9cc55898f1ffb4628049fe404623525b17090f5b.

Therefore Sir's existing pack measures G2 alone against the 3.1.0 playing implementation. Control/version/binary identity differs as disclosed; neither pack file nor parked branch was changed.

## 2. Diagnosis: Two Different Events

FEN:1nk2r2/5ppp/2p5/2b5/8/2B2q2/1pKP4/8 w - - 0 28.
History preserved from hist-g11_9, not replaced by a historyless FEN.

Original Muse setup reproduced against pinned e426969 and current code with KS disabled; exact bestmove/score/nodes/PV equality at all depths 1..13. UCI fresh game+ClearHash, Hash 64:
- Pawn first mate-class score depth 11: mate-10, c3b2,2714121nodes,5.320s; PV incomplete.
- G2 depth 11: -3263cp, c2b2,1409124nodes,2.788s.
- G2 first mate score AND complete PV depth 12: mate-6, c3b2,4893972nodes,8.654s.
- Pawn still has no complete legal mating PV through 13. Thus this is a one-depth score delay, NOT a later complete PV for G2 in that setup.

The2320cp total non-pawn material exceeds the1500 gate. The raw-eval gate actually fires; it is not a missed condition.
Diagnostic copies only, node/output equality verified:
- First numerical correction difference iteration4/qsearch: raw2091 + learned1 ->2092 with pawn,2091 with G2. G2 rejects it because abs(raw)>=1500. No immediate cutoff/alpha change at that event.
- First recorded path/window divergence iteration6 (KS OFF); iteration5 with KS ON.
- Corrected static values remain finite, not in the mate band. Different static/pruning/TT paths cause horizon sensitivity. Changing Hash changes the outcome; full16/32/64 and KS-off/on matrix is in context-summary.json.
- These observations do not identify a mathematically unsound pruning rule or justify threshold tuning.

The pack's KS-ON/Hash 16 setup has a different, real PV reconstruction problem:
- Pawn: first mate score and complete PV13.
- G2: first mate score11, but incomplete PV through 13.
- At depth 11 the root reports -99986 (mate-7). The reconstructed TT chain first switches at ply6 to Upper -99982 after exact mate entries are overwritten by different non-exact bounds. At depth 13 a different-key collision removes the entry at ply4.
- PV reconstruction follows this mixed/stale TT chain, not a retained search line. [Trace50385346095](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50385346095) preserves uninstrumented nodes/scores/PVs exactly.

## 3. Candidate: Reconstruction-Only Exact-Mate Cache

Feature corrhist-mateguard-matepv, **OFF by default**, implies G2 medium. No UCI/default/version/threshold change.
The search TT replacement/probe/cutoff/order logic is untouched. Only exact mate entries with moves are copied to a separate lazy 4096-entry reconstruction cache, with independent indexing and full-key checks; reset per root and on table reset. Cache collisions fail safely.
Only replace an incomplete PV if every cached entry matches the reported mate distance, the root move is unchanged, all moves replay legally without a rule draw/repetition, and the correct side is checkmated at exactly that distance. Otherwise keep the original PV.
No extra search or fabricated mate score. Fixed-depth search fields stay identical. Actual timed searches can still be affected by overhead; no timed-match acceptance is claimed.
The prior raw-cutoff relaxation corrhist-mateguard-pvdelay is REJECTED and not enabled in this candidate.

## 4. Gates And Before/After

Full unfiltered cargo suites: default 215 / G2 medium 219 / mate-PV 222; zero failures/ignored/filtered. Rustfmt and all-target Clippy -D warnings pass.
Three added tests cover overwritten TT recovery, leaving existing complete PVs alone, incomplete/wrong-distance/wrong-winner rejection, clearing, and mate on halfmove100.

G2-OFF/KS-ON matches unmodified RC dca6839 byte-for-byte with NO exclusions:
37 search, RC57,815 clock,280 virtual clock,327 UCI commands. Explicit bestmove/score/nodes/PV field proof has0 differences.

Frozen 100 file unchanged SHA54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8.
Original fresh lab32 method, requested depths 1..16, stop after first expected-sign mate score AND complete legal expected-winner mating PV, KS ON for all variants. No timeout/incomplete measurements.

| Compared with correction-OFF | Mate score later/equal/earlier | Complete PV later/equal/earlier |
|---|---:|---:|
| Pawn |9 /86 /5 |9 /84 /7 |
| G2 |0 /100 /0 |0 /98 /2 |
| G2 + PV cache |0 /100 /0 |0 /97 /3 |

Candidate vs G2: first mate depth100equal; first complete PV99equal,1earlier,0later.
Independent mixed-026: mate score9 in both; complete PV12 ->11.
691 paired mate-depth observations have identical bestmove/score/nodes/depth/leafNodes/cutoffs/stop/stats. No new complete-PV delay.

37-position UCI mate-delay sweep: fresh game, Hash 64, requested depths 1..12, full PV replay.
29 positions have neither event within12 (not a miss through 16); the8 event-bearing positions have identical first mate and complete-PV depths before/after.
All444 paired searches retain identical search fields/nodes and preserve every existing complete PV.

Target KS-ON/Hash 16 micro:
| Depth | Mate score / bestmove / nodes (both) | Old PV | Candidate PV |
|---|---|---|---|
|11 | -7 / c3b2 /1269686 |17plies, incomplete |14plies, legal mate |
|12 | -7 / c3b2 /1696210 |17plies, incomplete |14plies, legal mate |
|13 | -7 / c3b2 /3016302 |4plies, incomplete |14plies, legal mate |

Extended Hash 64 target through 16: all requested-depth bestmoves/scores/nodes unchanged; first mate and completePV13 in both, complete correct mate at16. This does not erase the disclosed Hash 32 finite-score horizon or KS-OFF original delay.

Descriptive candidate time change versus G2:
- Frozen 100 searches to first score+PV event:-0.90% (150.305s vs151.663s; different amount of work once a PV completes earlier).
- All 37 x12 UCI searches:+0.62% (263.552s vs261.938s; identical nodes).
- Hash 16 target depth 11, four alternating pairs:+0.46% median.
- Hash 64 target depth 13, four alternating pairs:-0.33% median.
Hosted timings include process/startup and scheduling noise; not a speed confidence interval, NPS/Elo claim or strength acceptance.

## 5. Evidence And Status

- [Actual published-control proof and context50382941822](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50382941822).
- [TT/PV trace50385346095](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50385346095).
- [Focused candidate50386647718](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50386647718).
- [Final suites/parity/sweeps50388225368](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50388225368).
- [Full raw mate/37 report artifact](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50388225368/artifacts/17267274669),30-day retention.
- [Depth16 target artifact](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50388225368/artifacts/17268531212),30-day retention.
- Committed matepv-summary.json, matepv-mates100-summary.json, matepv-corpus37-summary.json, matepv-target.json, matepv-disabled-parity.json, micro/context/trace and source-control proofs preserve key evidence.

One initial full run50386647599 failed rustfmt only before compilation; canonical formatting was committed and final full gate passes. The micro's formatted source and final source have identical semantics. Duplicate unchanged diagnostic50382941744 was intentionally canceled, not counted as a test failure or rerolled strength result.

**Hold as a PV-quality candidate only.** It does not improve fixed-depth move choice or clear the original KS-OFF score delay, so do not advertise it as a strength candidate. No games started. No pack replacement, default promotion, merge, tag or release. Sir's existing G2 pack remains the next playing-strength experiment.
