# Coach 3 Pawn Correction Mate Sweep

## Bottom Line
On this frozen 100-position diagnostic, pawn-only correction delays the first complete legal mating PV in **10** positions, ties in **84**, and is earlier in **6**. The largest delay is two requested depths; the other nine delays are one depth. **Neither build misses any reference mate or complete mating PV through requested depth 16**: off finishes all events by 13, pawn by 14. No engine/default changes or games were made.

| Event | Pawn Later | Equal | Pawn Earlier | Pawn Missing Through 16 | Off Missing Through 16 |
| --- | ---: | ---: | ---: | ---: | ---: |
| First reference-sign mate-class score | 8 | 86 | 6 | 0 | 0 |
| First complete legal reference-winner mating PV | 10 | 84 | 6 | 0 | 0 |

The known mate-6-2 observation reproduces: first mate score 9/9, first complete PV 10/11 (off/pawn). hist-g11_20 is 6/6 for mate score and 8/8 for complete PV.

## All Complete-PV Delays
| Fixture | Family | SF Reference Mate | Off Score Depth | Pawn Score Depth | Off Complete PV | Pawn Complete PV |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| mixed-003 | Q / r | 7 | 7 | 7 | 7 | 8 |
| mixed-024 | Q / r | 6 | 8 | 9 | 9 | 10 |
| mixed-044 | RR / p | 5 | 6 | 6 | 7 | 9 |
| mixed-084 | QN / rp | 7 | 7 | 8 | 9 | 10 |
| mixed-085 | RR / qpp | 6 | 7 | 7 | 12 | 13 |
| mixed-087 | R / b | 8 | 9 | 10 | 9 | 10 |
| mixed-088 | QN / rp | 8 | 9 | 9 | 9 | 10 |
| mixed-090 | BB /  | 7 | 7 | 8 | 7 | 8 |
| mixed-092 | RBN / rpp | 8 | 13 | 14 | 13 | 14 |
| sentinel-mate-6-2 | prior-sentinel | 6 | 9 | 9 | 10 | 11 |

Family notation lists the winning side's non-king pieces / the defender's pieces; p means pawn. Five delays contain pawns; five do not. Six earlier-PV fixtures: mixed-047, mixed-068, mixed-075, mixed-093, mixed-095, mixed-096. The full 100-row table is in results/summary.json; results/observations.jsonl preserves all 1,400 measured depth rows including moves, legal PVs, scores and node counts.

## Frozen Corpus and Method
- Branch codex/coach3-mate-sweep starts at latest observed core **293b65772ad1dd432a12aa3b2c05b0e0b6242d48**. Engine source, Cargo features/defaults and existing workflows are byte-unchanged from that base.
- Selection protocol committed before selection: 1aa61c421e80a1a2dee76937c04890c91cb6b5d4. Fixed seed and quotas; selection uses only Stockfish, never Coach outcomes.
- Exactly 100 positions: 98 new (14 at each reference mate length 2..8) plus two prior sentinels. Fourteen material families, 71 positions with pawns, 50 White-to-move / 50 Black-to-move. Only seven are KQK. Ninety-nine are winning mates for the side to move; hist-g11_20 is a losing mate.
- Stockfish **17.1**, one thread, 32 MB Hash, confirms each reference mate length in cold-Hash depth-20 and depth-24 searches; every stored reference PV legally ends in mate. Selection code and all oracle records are in plan.json and fixtures.json.
- The complete fixture file was committed as **96e614661beab19187b3297a54c7c2faac84ab4d before any Coach build/search**. Its SHA-256 is `54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8`; no FEN or quota was changed after Coach observations.
- Rust 1.100.1 release builds: --no-default-features --features coach2-search (off), versus --no-default-features --features coach3-corrhist (pawn). Same 32 MB Hash, one worker, ordinary release without PGO.
- Each requested depth 1..16 starts a fresh process/Search with no prior game, TT or learned correction state. Learning within iterative deepening remains normal. Stop measuring a variant only when both first events are recorded, or requested depth 16 finishes.
- The lab score is **White-relative**, not side-to-move-relative. Raw scores are retained; the diagnostic normalizes the sign before matching the reference. Mate class is 90,000 <= |score| <= 100,000. A PV counts only after python-chess 1.11.2 legally replays every move to checkmate for the expected winner, with no earlier rule-draw termination.
- Requested depth and actual completed depth are stored separately. This measures first requested depth, not exact mate distance, wall-clock speed, forced-mate proof or playing strength. A legal mating PV is one line, not proof that every defence loses in that distance.

## Timing by Reference Length
| SF Reference Mate In | Positions | PV Later | Equal | PV Earlier |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 14 | 0 | 14 | 0 |
| 3 | 14 | 0 | 14 | 0 |
| 4 | 15 | 0 | 15 | 0 |
| 5 | 14 | 1 | 13 | 0 |
| 6 | 15 | 3 | 10 | 2 |
| 7 | 14 | 3 | 7 | 4 |
| 8 | 14 | 3 | 11 | 0 |

Among the 98 newly selected positions, PV timing is later in 9, equal in 83, earlier in 6. Overall mean first requested depth: mate score 5.88 off vs 5.90 pawn; complete PV 6.98 vs 7.02. These averages are descriptive only. This deliberately sparse synthetic, mate-selected corpus is not a representative sample of game positions; do not translate 10/100 into a game-loss rate or Elo estimate. Stockfish's reference mate lengths are corroborated search results, not exhaustive/tablebase DTM proofs.

## Verification and Provenance
- Final **green CI**: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50222472467 at 28a6e2812154050f04f9758e6acaf554aac6f7d9. Five diagnostic unit tests cover White/Black score conventions, truncated vs complete PVs, wrong signs, illegal moves, thresholds and missing-result comparisons. Scope and fixed-corpus guards pass.
- Engine build/test job: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50212806940/job/154861299642. Formatting, strict Clippy for both builds and **418 Rust test executions** pass; these are executions across configurations, not 418 unique tests. Both binaries were built from fixture commit 96e6146, whose engine tree is unchanged from 293b657.
- An initial reporting bug treated lab scores as side-relative. That caused unnecessary deeper Black-root searches, not an engine defect. The initial sweep was stopped; raw observations were retained and reclassified. 108 variant measurements were reused; 92 missing measurements were completed with the **identical tested binaries, fixtures, Hash and depth policy**. The repair process deadline was 1,200 seconds instead of 300; it is an external safety timeout, not an engine time control. Repeated already-observed prefixes must match stdout SHA-256 exactly.
- Observations after the preregistered stopping event were excluded from the corrected timing trace, not counted as misses. Every one of the original 100 FENs remains present. Final unresolved/censored measurements: **0**; wrong-sign mate scores: **0**; illegal accepted PVs: **0**.
- Raw normalized results and repair log: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50222472467/artifacts/17193612294 (expires 2027-01-17). Committed summaries and observations preserve the useful evidence beyond artifact expiry.
- Reproduction: the checked-in workflow reuses the original binary/shard artifacts while retained. For an independent fresh run of the same frozen corpus, remove mode.json on a diagnostic branch; the existing build and ten-shard path then runs without regenerating fixtures. No default or engine change is needed.

Conclusion: pawn correction can delay mating-PV completion in a minority of this set, but also helps some positions, and no persistent miss was observed. Keep the ten delayed rows as diagnostics for future measured changes; this job does not justify a default change by itself.
