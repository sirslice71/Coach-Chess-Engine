# Non-pawn correction follow-up

## Bottom line
Use **half weight versus pawn-only** for the proposed 1,500-game experiment, not full weight. Half weight restores hist-g11_20's depth-6 mate score and changes the same three best moves as full weight in the 37-row corpus. This is a match candidate, not a strength acceptance; no games were started. Work stays on codex/coach3-corrhist-nonpawn; core/main were not touched.

## Why the sentinel changes
Stockfish 17.1 at depth 24 confirms mate against the side to move in 4. Starting FEN: `8/8/8/2kn1P1p/p6p/8/1r6/5K2 w - - 2 51`.
The root move is f5f6 throughout. This is a **quiescence stand-pat/search-horizon effect**, not a correction converting a mate score into centipawns:
- Correction is applied to ordinary static evaluations in nodes whose searches can later discover mate. Existing learning excludes mate-class search results.
- The actual mate threshold is +/-90,000; MATE is 100,000. Across all four depth-6..12 probes the largest absolute raw static evaluation is 3,085 cp. Instrumentation records zero near-band calls and zero band crossings.
- The old correction path already clamps corrected static values inside the mate band; it does not add correction to terminal or returned search mate scores. Hypothetically, its clamp could erase a raw mate-class static score. No such raw score occurs here.
- At depth 6 full weight visits 12,400 main nodes versus pawn-only 61,028: the changed stand-pat bounds cause a different selective search to stop short of the mating continuation.
- Disposable full-weight ablations: no quiescence correction restores -99992 (61,159 nodes); no main-search correction remains -1814 (12,248); disabling razor, reverse futility or SEE separately also remains -1814. No ablation is applied to production.
- Full weight first reports -99992 at depth 7; half/off/pawn already report it at 6 (the lowest depth requested for this probe). All four produce an independently replayed complete checkmating PV at depth 8. Earlier PVs are legal but truncated, not proof of a false mate.
- Instrumented scratch builds reproduce ordinary stdout byte-for-byte. Full weight still has the one-iteration sentinel delay: the arithmetic guard is not claimed to fix selective horizon effects generally.

| Requested Depth | Off | Pawn | Full | Half |
| ---: | ---: | ---: | ---: | ---: |
| 6 | -99992 | -99992 | -1814 | -99992 |
| 7 | -99992 | -99992 | -99992 | -99992 |
| 8 | -99992 | -99992 | -99992 | -99992 |
| 9 | -99992 | -99992 | -99992 | -99992 |
| 10 | -99992 | -99992 | -99992 | -99992 |
| 11 | -99992 | -99992 | -99992 | -99992 |
| 12 | -99992 | -99992 | -99992 | -99992 |

## Changes and compatibility
- New default-off **build option** `--corrhist-nonpawn-half`, Cargo feature `corrhist-nonpawn-half` (implies non-pawn and pawn). No new runtime UCI option or advertised line.
- Pawn weight stays full; each non-pawn entry is divided by 512 rather than 256 before truncation toward zero. Maximum combined correction: +/-128 cp instead of full weight's +/-192. Learner updates and per-table stored limits are unchanged.
- Non-pawn builds alone use a guarded static-evaluation helper: skip correction when |raw| >= 89,808 and reject any corrected value entering |score| >= 90,000. Preserve raw mate-class scores unchanged. Tests cover both signs, boundary values, signed truncation and caps. This is defensive numeric safety, not a general mate-completeness guarantee.
- Correction-off and pawn-only code paths are unchanged. Both match frozen a056b77 stdout byte-for-byte on all 37 search rows; pawn-only additionally matches unmodified a8e16d7 for search, 815 clock and 280 virtual-clock rows in standard CI.
- Only production search touch beyond corrhist.rs is the feature-gated call inside Search::corrected; move generation, evaluation terms, pruning rules, clock policy and UCI output were not altered.

## 37-row diagnostic
The committed weight-comparison.json contains every row's move, score, main and leaf nodes. Main-node totals:
| Variant | Main Nodes | Versus Pawn | Changed Best Moves Versus Pawn |
| --- | ---: | ---: | ---: |
| Off | 2070358 | -14.30% | 2 |
| Pawn | 2415735 | control | 0 |
| Full | 2262876 | -6.33% | 3 |
| Half | 2212859 | -8.40% | 3 |

Half uses 2.21% fewer main nodes than full; main+leaf counts are diagnostic work counters, not timing or Elo. Both non-pawn variants change hist-g11_6 (b8d7 -> a7a5), end-e1 (b1d2 -> b1c3), end-e8 (d1e3 -> e5e6). Only full loses the mate-class sentinel score at depth 6.

## Ten Reference Mate Positions
The committed fixture set was selected before half-weight observations: two independent KQK positions for each Stockfish-reported mate length 2..6. Stockfish 17.1 corroborates the reference score at depths 20 and 24, and every reference PV legally ends in mate. These are reference-engine mate estimates, not tablebase/exhaustive DTM proofs.
All four builds first report a winning mate-class score at the **same requested depth in all ten**:
| Fixture | Reference Mate In | Off | Pawn | Full | Half |
| --- | ---: | ---: | ---: | ---: | ---: |
| mate-2-1 | 2 | 2 | 2 | 2 | 2 |
| mate-2-2 | 2 | 2 | 2 | 2 | 2 |
| mate-3-1 | 3 | 4 | 4 | 4 | 4 |
| mate-3-2 | 3 | 4 | 4 | 4 | 4 |
| mate-4-1 | 4 | 5 | 5 | 5 | 5 |
| mate-4-2 | 4 | 6 | 6 | 6 | 6 |
| mate-5-1 | 5 | 6 | 6 | 6 | 6 |
| mate-5-2 | 5 | 7 | 7 | 7 | 7 |
| mate-6-1 | 6 | 7 | 7 | 7 | 7 |
| mate-6-2 | 6 | 9 | 9 | 9 | 9 |

Limit: first mate-class score is not identical to a complete PV or an exact-distance proof. On mate-6-2 the first complete checkmating PV appears at depth 10 off versus 11 for all three correction builds; this already occurs with pawn-only. On mate-5-2 it appears at 12 off versus 9 for all correction builds. Other complete-PV depths are equal. Thus the stronger claim "all builds produce complete mating PVs no later than off in every position" is **not** satisfied. No non-pawn variant introduces a complete-PV delay versus pawn-only on these ten. Shallow mate distances/selected moves sometimes differ from the reference; full details are retained in mate-details.json. No baseline behavior was changed to conceal these limitations.

## Verification and Pack
- Standard CI: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50201168003, green at d5d398594f9be4b6acb3f7dcb80ce0dee9412c52: format, strict lint, 1,293 Rust test executions across configurations, unchanged search/clock/UCI/evaluation parity and non-pawn PGO diagnostics.
- Follow-up CI: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50202750259, green at 655af3c98719c7b10204dfb2095442bec8ce197e: 9 half-weight correction tests, strict lint, build-switch routing checks, depth sweeps, 10-mate diagnostic and all three Windows PGO v3 variants byte-identical to respective ordinary builds on all 37 rows.
- The only diff between those tested commits is the new pack helper and its workflow wiring; engine source, Cargo features and build_pgo.py are identical. The evidence commit adds only notes/data.
- Frozen off/pawn stdout parity is checked separately from feature-on observations; old oracles and default behavior are not rebaselined. The ten-mate diagnostic reports first-score and complete-PV depths separately rather than treating a truncated PV as a failed mate proof.
- Independent legality: python-chess 1.11.2 replays all observed PVs; mate oracle is Stockfish 17.1, not Coach. Exact DTM is not independently proven by these searches.
Build from coach3/:
```powershell
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist-nonpawn-half
```
PGO x86-64-v3 pack: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50202750259/artifacts/17185783834 (expires 2027-01-17).
Use coach3-pawn-v3.exe as control and coach3-half-v3.exe as candidate; coach3-full-v3.exe is supplied for comparison only. CPU must support x86-64-v3. Keep Hash, threads, clocks, paired openings and adjudication equal; OpeningVariety off for external starts, distinct match player names. The PGO switch preserves old routes and isolates half outputs under target/pgo-corrhist-nonpawn-half-*.
Raw diagnostic: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50202750259/artifacts/17185294473.
