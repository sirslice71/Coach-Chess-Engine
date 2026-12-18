# Pawn Correction Mate Guard: Results

## Bottom Line
No preset meets the preregistered full-clear criterion, so **none is promoted as a cleared 3.1 candidate**. All reduce the existing mating-PV delays without introducing a new delayed row, but at least one remains. G2 is the smallest measured speed cost and removes nine of ten PV delays; G3 removes a different nine. No games were started and no defaults changed.

Branch: codex/coach3-corrhist-mateguard. Base: released c9578b6a66c74c3d269db01d9be2b978589b0379. Tested source: e42696937ad5dcb3ccb85b79022ccf6de9a0defb. Core/main, codex/coach-3.0 and v3.0.0 were not modified.

## Presets, Fixed Before Tests
Preregistration commit: e9cc25979cf84e0d1d7afc8f7fd12435d6548c30. Thresholds were not changed after outcomes.
- G1: |raw| >= 2000 cp OR non-pawn material <= 1000 cp. Narrow protection for overwhelming evals and small endings.
- G2: |raw| >= 1500 cp OR material <= 1500 cp. Extends the material gate to Q-vs-R.
- G3: |raw| >= 1000 cp OR material <= 2000 cp. Broad endgame rollback including the delayed QN-vs-R, RR-vs-Q and RBN-vs-R families.
Material includes both colours' knights/bishops/rooks/queens only, using existing Coach SEE values 300/310/500/900. Each condition is inclusive. Only correction application is skipped: the learner, update eligibility and search policies are unchanged. Thresholds are tested as combined OR presets; this experiment does not independently attribute their effects to the raw-eval and material parts.

Cargo feature corrhist-mateguard implies pawn correction and selects G1. corrhist-mateguard-medium selects G2, corrhist-mateguard-wide selects G3; all are off by default. If selectors are combined, wide takes precedence. No runtime UCI option or line was added. The only search production-code touch is a feature-gated early return from Search::corrected.

## Unchanged 100-Position Mate Corpus
All five builds rerun the original frozen FENs (SHA-256 54dd3dad180fd4e955a60e3c913d12845b664285d9be04a6a077e1afe36730b8), with the accepted requested-depth-1..16/fresh-Search method. Same lab Hash 32 MB, one worker, Rust 1.100.1 release x86-64-v3, no PGO. White-relative lab scores are normalized for Black roots. python-chess 1.11.2 checks every reported PV's legality and terminal winner, excluding prior rule-draw terminals. Zero incomplete measurements, missing mate/PV events, wrong-sign mate scores or accepted illegal PVs.

Counts below are later / equal / earlier than correction off:
| Variant | First Mate Score L/E/E | First Complete Mating PV L/E/E |
| --- | ---: | ---: |
| pawn | 8 / 86 / 6 | 10 / 84 / 6 |
| g1 | 1 / 98 / 1 | 2 / 96 / 2 |
| g2 | 0 / 100 / 0 | 1 / 97 / 2 |
| g3 | 0 / 100 / 0 | 1 / 98 / 1 |

No new delayed rows for any guard on either event, and none of the original ten becomes worse than pawn-only.
- G1 leaves a mate-score delay at mixed-084, and PV delays at mixed-084 and mixed-088.
- G2 removes all mate-score delays, but leaves mixed-084's complete-PV delay.
- G3 removes all mate-score delays, but leaves mixed-092's complete-PV delay.
- G2/G3 are not monotonically interchangeable: the wider gate clears mixed-084 but does not clear mixed-092. No post-result threshold/hybrid was tried.

### Original Ten Delayed Rows
First requested depth with a complete legal mating PV:
| Fixture | Off | Pawn | G1 | G2 | G3 |
| --- | ---: | ---: | ---: | ---: | ---: |
| mixed-003 | 7 | 8 | 7 | 7 | 7 |
| mixed-024 | 9 | 10 | 9 | 9 | 9 |
| mixed-044 | 7 | 9 | 7 | 7 | 7 |
| mixed-084 | 9 | 10 | 10 | 10 | 9 |
| mixed-085 | 12 | 13 | 10 | 8 | 12 |
| mixed-087 | 9 | 10 | 9 | 9 | 9 |
| mixed-088 | 9 | 10 | 10 | 9 | 9 |
| mixed-090 | 7 | 8 | 7 | 7 | 7 |
| mixed-092 | 13 | 14 | 13 | 13 | 14 |
| sentinel-mate-6-2 | 10 | 11 | 10 | 10 | 10 |

Mate-score depths for these rows, all 500 variant measurements and all 3,488 stopping-trace depth observations are committed under results/. The synthetic mate-selected corpus is a diagnostic, not a game distribution or Elo estimate. A legal mating PV is one line, not proof against every defence or exhaustive DTM.

## 37-Row Changes Versus Pawn-Only
Every move change or absolute White-relative score swing >300 cp:
| Guard | Row | Move | Score | Delta |
| --- | --- | --- | ---: | ---: |
| g1 | end-e1 | b1d2 -> c6c7 | 616 -> 646 | 30 |
| g2 | end-e1 | b1d2 -> c6c7 | 616 -> 646 | 30 |
| g2 | end-e5 | e7d6 -> e7h4 | 587 -> 553 | -34 |
| g2 | end-e10 | b2c3 -> b2c3 | -2129 -> -2716 | -587 |
| g3 | end-e1 | b1d2 -> c6c7 | 616 -> 646 | 30 |
| g3 | end-e5 | e7d6 -> e7h4 | 587 -> 553 | -34 |
| g3 | end-e10 | b2c3 -> b2c3 | -2129 -> -2716 | -587 |

G2/G3's -587 cp change is finite-to-finite with the same best move, not a mate-band crossing. The experiment does not establish which score is better; it needs independent analysis before strength acceptance. No other >300 cp swing and no mate-class transition occurs in this set. hist-g11_20 remains f5f6 / -99992 for all five builds at every requested depth 6..12.

## Speed: Depth 11
The ten IDs fixed in plan.json all actually complete depth 11. One untimed warmup per variant; four alternating pawn-guard / guard-pawn corpus repeats per preset on one hosted runner. All repeats reproduce the same per-variant search output. Times include process startup; node totals are main-search nodes, not all evaluation work. Pawn control: 8,154,430 main nodes per corpus.
| Guard | Median Guard/Pawn Time | Extra Time | Main Nodes |
| --- | ---: | ---: | ---: |
| g1 | 1.0644x | +6.44% | 8908693 |
| g2 | 1.0173x | +1.73% | 8446553 |
| g3 | 1.0361x | +3.61% | 8608822 |

Raw timings, paired order, leaf nodes and completed depths are in results/speed.json. Four descriptive repeats are not a confidence interval, universal overhead estimate, or playing-strength result. Different node counts show this is not a pure microbenchmark of the gate helper.

## Parity, CI and Reproduction
Green run: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50235965554
- 436 Rust test executions pass across configurations, including unchanged off/pawn suites and boundary/application tests at every guard preset; five diagnostic method tests and strict guard-path Clippy pass. Formatting passes.
- Against unmodified c9578b6, both current off and pawn-only builds are **byte-identical** on 37 search, 815 clock, 280 virtual-clock and 327 UCI-script rows.
- The UCI byte comparison uses an external wrapper around the unmodified public UciSession hook, with a deterministic clock (0 + nodes*0.1 ms) so timed-command responses can be compared exactly. This covers the existing commands/sessions/options; no engine hook was added or changed. It does not claim scheduler-dependent real-wall-clock output bytes are invariant.
- Build/parity job: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50235965554/job/154936926369
- Search/clock/UCI/37-row/sentinel diagnostic: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50235965554/job/154941337782
- Mate aggregate: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50235965554/job/154944892808
- Speed: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50235965554/job/154942601242

Build with --no-default-features --features corrhist-mateguard (G1), corrhist-mateguard-medium (G2), or corrhist-mateguard-wide (G3). Scripts/workflow preserve all input and timing policies. Evidence-only final commit changes no tested source. No version bump, release asset, game, merge, default change or protected-ref write was made.
