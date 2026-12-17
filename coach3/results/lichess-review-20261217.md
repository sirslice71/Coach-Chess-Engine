# Coach 2.0.0 Lichess Review: Bottom Line

- **Forcing tactics / material:** 12 affected non-wins (10 losses, 2 draws), 11 game points foregone; 5.57 Stockfish-modeled expected-score points lost on the selected moves.
- **King safety / perpetual checks:** 9 affected non-wins (5 losses, 4 draws), 7 game points foregone; 4.26 Stockfish-modeled expected-score points lost on the selected moves.
- **Endgames / liquidation:** 8 affected non-wins (6 losses, 2 draws), 7 game points foregone; 3.92 Stockfish-modeled expected-score points lost on the selected moves.

These are diagnostic priorities, not promises to recover those points. Game points foregone means 1 per loss and 0.5 per draw, assigned once by the critical-move theme; it is NOT a causal estimate. The modeled column sums SF19 WDL changes at selected moves, can include later recoveries, and is not calibrated to Coach or an Elo gain. No engine code changed.

## Sample and Method

- Base: `b34a0fc4249ebbbf5c2164ef261c08d29cbddd34`. Analysis branch only: `codex/coach3-lichess-review`; core and draw-fix branches untouched.
- Input: `lichess_Coach_UCI_2026-12-17.pgn`, SHA256 `c65bf65445ed514e3e9ff837a3a7618264bf38a8e04077e7aba4814d067e1a25`. 99 legal games, UTC 2026-12-16 through 2026-12-17; 62 wins, 10 draws, 27 losses: **67/99 = 67.7%**. 60 distinct opponents, Lichess ratings 1299-2527. White 38.5/53; Black 28.5/46. These are Lichess ratings, not CCRL ratings.
- Treated as released 2.0.0 per Sir. The PGN only identifies Coach_UCI; it cannot verify the binary, options, book settings, depth or nodes. Opening-table/book involvement is unknown, so early mistakes cannot automatically be blamed on search/evaluation.
- Reference: **Stockfish 19**, full strength, Threads=1, Hash=256 MB; no Coach fallback. Engine SHA256 `45bc8e4969147db9c2eb533810637994619bff0eacc81ccfd9854394901bcbd0`. Python chess 1.11.2 independently replayed games and checked fixture moves/PVs.
- Discovery: all 2,694 Coach moves in non-wins at 40k nodes. Then EVERY Coach move through the first clear error audited at 300k nodes. Candidate best move and forced played move separately confirmed at 2m nodes. Only last completed unbounded root iterations are used; tables cleared, full history preserved. First slip loses >=50 cp at both confirmation budgets; >=100 cp at both is clear. Earlier moderate slips and later first-clear errors are distinct fixtures.
- Also confirm the three largest full-game scan WDL drops per non-win; the largest confirmed drop among those and the first error is the critical case. It is not necessarily globally largest. All scores below are pawns from Coach's perspective: best / played. Reference node budgets are caps; actual completed-iteration nodes/depths are recorded.
- Test set: [turning-points.json](../reference-inputs/lichess-20261217-turning-points.json), 81 legal positions, covering all 37 non-wins. Retain history for repetition and disable opening variety/books when probing. These are retuning diagnostics, not exact-move or arbitrary-depth pass/fail oracles.

## Theme Counts

| Critical-move primary theme | Games | Losses / draws | Game points foregone | Modeled points |
|---|---:|---:|---:|---:|
| Forcing tactics / material | 12 | 10 / 2 | 11 | 5.57 |
| King safety / perpetual checks | 9 | 5 / 4 | 7 | 4.26 |
| Endgames / liquidation | 8 | 6 / 2 | 7 | 3.92 |
| Development / coordination | 4 | 4 / 0 | 4 | 1.41 |
| Pawn breaks / structure | 4 | 2 / 2 | 3 | 1.06 |

One primary theme per game; labels overlap conceptually (e.g. an endgame skewer is tactical). Particularly useful gates: 6certIXu (rook liquidation into Bh4 skewer), BaPr1YMs (winning king move versus forced perpetual), TDBX5t4u (drawn rook ending lost by king placement), and LG0odGJR (ignoring checks against an exposed king).

## Every Loss and Draw

First is the earliest confirmed >=50 cp slip at these budgets, not proof there was no earlier subtle error. `*` marks a moderate error; `!` marks an already-worse position (best <= -1.50). JSON separately preserves later first-clear errors. Critical is the more result-relevant confirmed swing after allowing for recoveries.

| Game / Coach result | First error -> better; best / played | Critical error -> better; best / played | Critical theme |
|---|---|---|---|
| [sIE8e6V6](https://lichess.org/game/sIE8e6V6) L | 4...Qh4* -> Nf6; -0.07 / -0.62 | 6...Nb4 -> Bb4+; +0.00 / -1.48 | Development / coordination |
| [4MyJ4llc](https://lichess.org/game/4MyJ4llc) L | 11...O-O-O* -> Be4; -0.30 / -1.18 | 14...Qa5 -> c4; -0.79 / -2.17 | Pawn breaks / structure |
| [8kx3Df02](https://lichess.org/game/8kx3Df02) D | 8...d4* -> Bd7; +0.33 / -0.36 | 31...Qxg2+ -> Qe3+; +0.81 / -4.36 | Forcing tactics / material |
| [nspk0yuV](https://lichess.org/game/nspk0yuV) L | 5.Bd3* -> Nd3; +0.40 / -0.56 | 6.Ng4* -> Nf3; -0.54 / -1.36 | Development / coordination |
| [iSBwqWDV](https://lichess.org/game/iSBwqWDV) L | 11.Qb3* -> Bb3; +0.19 / -0.43 | 13.Qb6 -> Qc3; -0.38 / -2.91 | Development / coordination |
| [Xll6ZUUC](https://lichess.org/game/Xll6ZUUC) D | 7...Nbxd7* -> Qxd7; -0.92 / -1.63 | 23...Qxf3 -> Qc2; +0.50 / -1.55 | Endgames / liquidation |
| [Ams3qXEC](https://lichess.org/game/Ams3qXEC) L | 10...dxe4* -> dxc4; -1.11 / -2.08 | 10...dxe4* -> dxc4; -1.11 / -2.08 | Pawn breaks / structure |
| [yQ1S6bmn](https://lichess.org/game/yQ1S6bmn) D | 12.b3* -> e4; -0.34 / -1.36 | 12.b3* -> e4; -0.34 / -1.36 | Pawn breaks / structure |
| [bubcNVFv](https://lichess.org/game/bubcNVFv) D | 18.cxd5* -> Qd2; -0.23 / -1.05 | 18.cxd5* -> Qd2; -0.23 / -1.05 | King safety / perpetual checks |
| [Zl3idP8h](https://lichess.org/game/Zl3idP8h) L | 7...Ba6 -> Qb6; -0.33 / -2.43 | 12...Nd7 -> e6; +0.29 / -1.70 | Forcing tactics / material |
| [x39nkaHJ](https://lichess.org/game/x39nkaHJ) D | 11.Ba3 -> g3; -0.21 / -1.85 | 14.Nxc4 -> g3; +0.00 / -3.74 | Forcing tactics / material |
| [6certIXu](https://lichess.org/game/6certIXu) L | 4...Ne7* -> Nf6; -0.80 / -1.36 | 34...Rxe7 -> h6; -0.04 / -5.43 | Endgames / liquidation |
| [iGPlIhRH](https://lichess.org/game/iGPlIhRH) L | 13.Rfe1* -> Qa6; +0.08 / -0.68 | 14.Bg3 -> Rxe6; -0.58 / -2.60 | Forcing tactics / material |
| [J2CAHzs7](https://lichess.org/game/J2CAHzs7) L | 3.Nc3* -> dxc6; +0.81 / -0.06 | 3.Nc3* -> dxc6; +0.81 / -0.06 | Development / coordination |
| [RsOh9nOY](https://lichess.org/game/RsOh9nOY) L | 15...Nc4 -> O-O-O; +1.10 / -1.62 | 15...Nc4 -> O-O-O; +1.10 / -1.62 | King safety / perpetual checks |
| [Ntjc0crY](https://lichess.org/game/Ntjc0crY) L | 7.Bxb5 -> Ne5; +1.60 / -0.06 | 7.Bxb5 -> Ne5; +1.60 / -0.06 | Forcing tactics / material |
| [XUGpKNLl](https://lichess.org/game/XUGpKNLl) D | 18.fxe4* -> Rad1; +0.80 / +0.30 | 18.fxe4* -> Rad1; +0.80 / +0.30 | Pawn breaks / structure |
| [ckfyQ67j](https://lichess.org/game/ckfyQ67j) L | 18.Nd6+* -> Nc3; -0.01 / -0.53 | 20.Bb4* -> Re4; -0.19 / -1.30 | Endgames / liquidation |
| [BEK35jXG](https://lichess.org/game/BEK35jXG) L | 5...Bg4* -> Bf5; +0.83 / +0.10 | 10...Qxd4 -> e6; -0.35 / -3.91 | Forcing tactics / material |
| [T0yGAqxb](https://lichess.org/game/T0yGAqxb) L | 11...Rb8* -> Ng4; +8.38 / +6.37 | 60...Ra8 -> Kf7; +0.00 / -4.49 | Endgames / liquidation |
| [BaPr1YMs](https://lichess.org/game/BaPr1YMs) D | 25.Qb7 -> Rxf7; +4.72 / +3.00 | 39.Kg2 -> Kg1; +4.32 / +0.00 | King safety / perpetual checks |
| [1GjQYnjC](https://lichess.org/game/1GjQYnjC) L | 7...Qf6* -> Bd6; -0.25 / -0.99 | 15...Bxh2+ -> e3; +1.18 / -0.89 | Forcing tactics / material |
| [EMoevMDb](https://lichess.org/game/EMoevMDb) L | 20.a4 -> Qe2; -1.45 / -3.43 | 32.Rb2 -> Be1; +0.19 / -4.39 | Forcing tactics / material |
| [8zKtWMQV](https://lichess.org/game/8zKtWMQV) L | 10.Nf3 -> f4; +1.20 / +0.12 | 12.O-O -> Bb2; +0.03 / -1.17 | Forcing tactics / material |
| [RyLhgaHs](https://lichess.org/game/RyLhgaHs) L | 7.Bb5* -> dxc5; -0.17 / -0.78 | 9.Rb1 -> Bxf6; -0.90 / -2.05 | King safety / perpetual checks |
| [PovrcRzs](https://lichess.org/game/PovrcRzs) L | 41...b5 -> Qe7; +4.11 / +0.00 | 42...Qxb5 -> Kg7; +3.13 / +0.00 | King safety / perpetual checks |
| [LG0odGJR](https://lichess.org/game/LG0odGJR) L | 5...f5* -> c5; +0.21 / -0.40 | 28...Qe6 -> Bc2; +2.85 / -7.76 | King safety / perpetual checks |
| [9psMiTzg](https://lichess.org/game/9psMiTzg) D | 17.Bc4 -> Qc2; +2.20 / +0.55 | 38.Rff8 -> Rd8; +5.15 / +0.00 | Endgames / liquidation |
| [dCo04uTV](https://lichess.org/game/dCo04uTV) L | 5.d3* -> d4; +0.62 / -0.11 | 57.Ne6 -> Ne4; +0.00 / -5.76 | Endgames / liquidation |
| [9mKOl2H8](https://lichess.org/game/9mKOl2H8) L | 12...c6* -> Bxa2; +1.20 / +0.50 | 17...Nxf2 -> Nf6; -0.16 / -2.66 | Forcing tactics / material |
| [TDBX5t4u](https://lichess.org/game/TDBX5t4u) L | 14...h6 -> Bxg5; +4.48 / +1.89 | 52...Ke5 -> Kd5; -0.05 / -8.05 | Endgames / liquidation |
| [iTSCbz7q](https://lichess.org/game/iTSCbz7q) D | 5.Bc4* -> a3; +2.06 / +1.18 | 51.Rh8 -> Re3; +5.98 / +0.00 | King safety / perpetual checks |
| [n60zn48c](https://lichess.org/game/n60zn48c) L | 13...Bg6* -> Be4; -0.86 / -2.49 | 14...Qd7! -> Be4; -2.85 / -7.84 | Forcing tactics / material |
| [laKGFH5u](https://lichess.org/game/laKGFH5u) D | 14...Nf4 -> Ne7; -1.25 / -2.76 | 14...Nf4 -> Ne7; -1.25 / -2.76 | King safety / perpetual checks |
| [xrynUdBz](https://lichess.org/game/xrynUdBz) L | 19...Rfc8* -> Rac8; +0.12 / -0.57 | 34...Ra2 -> Rxb3; +0.98 / -1.44 | Forcing tactics / material |
| [7Rfw9SWU](https://lichess.org/game/7Rfw9SWU) L | 10...O-O-O -> Qc7; +0.07 / -1.05 | 11...a5 -> f6; -0.91 / -2.08 | King safety / perpetual checks |
| [aMjT5eTH](https://lichess.org/game/aMjT5eTH) L | 5.Bb5+* -> d4; +0.16 / -0.49 | 68.Rb6 -> Rc5; +0.01 / -3.96 | Endgames / liquidation |

## Draw Rules

| Game | Reconstructed ending | Draw-fix result impact |
|---|---|---|
| [8kx3Df02](https://lichess.org/game/8kx3Df02) | Threefold repetition | No direct change |
| [Xll6ZUUC](https://lichess.org/game/Xll6ZUUC) | Agreed draw (offer in PGN) | No direct change |
| [yQ1S6bmn](https://lichess.org/game/yQ1S6bmn) | Bare kings | No direct change |
| [bubcNVFv](https://lichess.org/game/bubcNVFv) | Fifty moves, halfmove 100 | No direct change |
| [x39nkaHJ](https://lichess.org/game/x39nkaHJ) | Fifty moves, halfmove 100 | No direct change |
| [XUGpKNLl](https://lichess.org/game/XUGpKNLl) | Fifty moves, halfmove 100 | No direct change |
| [BaPr1YMs](https://lichess.org/game/BaPr1YMs) | Threefold repetition | No direct change |
| [9psMiTzg](https://lichess.org/game/9psMiTzg) | Threefold repetition | No direct change |
| [iTSCbz7q](https://lichess.org/game/iTSCbz7q) | Threefold repetition | No direct change |
| [laKGFH5u](https://lichess.org/game/laKGFH5u) | Threefold repetition | No direct change |

All five repetition finals really repeat three times (not merely a next-move claim). All three fifty-move finals have halfmove=100 and are not checkmate. The bare-kings game was already drawn by Lichess. No recorded game ends in mate at halfmove 100. Thus neither held fix directly changes these recorded results; earlier engine choices could change in a replay, which was not tested. XUGpKNLl is a long locked-pawn/bishop draw; the cheap material detector intentionally does not recognize pawn-containing fortresses. Do not call that a proven engine defect.

## Clock Use and Time Controls

No Coach time forfeits recorded; the only time-forfeit game is lI2VMkZg, a Coach win at 30+0. No move exceeds max(3 x (remaining/30 + increment), 10% of remaining, 5 seconds). First moves excluded; reported clocks rounded to whole seconds, so inferred think times carry about +/-1 second uncertainty plus server/lag effects. Sub-second pacing cannot be inferred.

| Clock (seconds+increment) | Games | Coach W-D-L | Median / p95 / max move seconds |
|---|---:|---|---|
| 30+0 | 2 | 2-0-0 | 1 / 1 / 1 |
| 60+0 | 3 | 0-0-3 | 1 / 2 / 3 |
| 60+1 | 22 | 13-3-6 | 1 / 3 / 4 |
| 60+2 | 18 | 10-1-7 | 2 / 4 / 6 |
| 180+0 | 2 | 0-0-2 | 2 / 6 / 9 |
| 180+1 | 20 | 13-3-4 | 2 / 7 / 11 |
| 180+2 | 21 | 15-3-3 | 4 / 8 / 12 |
| 180+5 | 2 | 2-0-0 | 6 / 10 / 12 |
| 300+2 | 1 | 1-0-0 | 6 / 13 / 15 |
| 300+3 | 1 | 1-0-0 | 8 / 13 / 21 |
| 600+1 | 1 | 0-0-1 | 9 / 21 / 27 |
| 600+2 | 1 | 1-0-0 | 8 / 21 / 30 |
| 600+5 | 2 | 2-0-0 | 13 / 28 / 33 |
| 900+5 | 2 | 1-0-1 | 15 / 32 / 56 |
| 900+10 | 1 | 1-0-0 | 15 / 33 / 53 |

9 losses finish with at least 40% of the starting clock still showing: nspk0yuV (900+5, 451s), 6certIXu (60+2, 28s), iGPlIhRH (60+2, 26s), J2CAHzs7 (60+2, 28s), 1GjQYnjC (60+2, 34s), EMoevMDb (60+2, 38s), LG0odGJR (60+1, 29s), TDBX5t4u (60+2, 25s), n60zn48c (60+2, 38s). This suggests a clock-quality experiment may be worthwhile, especially 60+2, but does not prove that spending more time would find the reference move. No depth/search telemetry is supplied.
The 15 nominal >3x-share moves occur only late in zero-increment 30+0/60+0 games and use 1-3 reported seconds; they are quantization/low-clock flags, not convincing gross overspending. The 60+0 loss T0yGAqxb ends with only 2s remaining but was not a recorded flag loss.

## Opening Disadvantages

Operational opening checkpoint: after Black's 12th move, reference <= -1.00 for Coach, confirmed with 1m nodes. 22 games qualify (9 losses, 3 draws, 10 later wins). This measures the played line, not the objective merit of its named opening. JSON includes the exact 24-ply line, FEN and move-10/move-12 scores. Book/table versus search attribution is unknown.

| Game | Coach | ECO / played opening | Move-12 evaluation |
|---|---|---|---:|
| [sIE8e6V6](https://lichess.org/game/sIE8e6V6) | black | C45 Scotch Game: Steinitz Variation | -7.60 |
| [nspk0yuV](https://lichess.org/game/nspk0yuV) | white | C25 Vienna Game | -1.27 |
| [Xll6ZUUC](https://lichess.org/game/Xll6ZUUC) | black | B54 Sicilian Defense: Modern Variations, Main Line | -2.63 |
| [Ams3qXEC](https://lichess.org/game/Ams3qXEC) | black | D37 Queen's Gambit Declined: Three Knights Variation | -2.00 |
| [OxMzNLT8](https://lichess.org/game/OxMzNLT8) | white | A45 Queen's Pawn Game: Chigorin Variation | -5.00 |
| [H2dWl56J](https://lichess.org/game/H2dWl56J) | black | D02 Queen's Pawn Game: Symmetrical Variation, Pseudo-Catalan | -1.34 |
| [Zl3idP8h](https://lichess.org/game/Zl3idP8h) | black | D21 Queen's Gambit Accepted: Normal Variation | -1.47 |
| [x39nkaHJ](https://lichess.org/game/x39nkaHJ) | white | C02 French Defense: Advance Variation, Nimzowitsch System | -2.08 |
| [WaH3GfzP](https://lichess.org/game/WaH3GfzP) | white | C47 Four Knights Game: Scotch Variation Accepted | -3.82 |
| [BEK35jXG](https://lichess.org/game/BEK35jXG) | black | B15 Caro-Kann Defense | -2.23 |
| [kdkv0iSH](https://lichess.org/game/kdkv0iSH) | white | A43 Benoni Defense: Benoni-Indian Defense | -1.28 |
| [EMoevMDb](https://lichess.org/game/EMoevMDb) | white | D04 Queen's Pawn Game: Colle System, Anti-Colle | -1.03 |
| [8zKtWMQV](https://lichess.org/game/8zKtWMQV) | white | C47 Four Knights Game: Scotch Variation | -1.05 |
| [RyLhgaHs](https://lichess.org/game/RyLhgaHs) | white | A46 Queen's Pawn Game: Veresov Attack, Classical Defense | -2.28 |
| [9oMf9z4Y](https://lichess.org/game/9oMf9z4Y) | black | B17 Caro-Kann Defense: Karpov Variation | -1.42 |
| [OtURvYTY](https://lichess.org/game/OtURvYTY) | white | D02 Queen's Pawn Game: Zukertort Variation | -3.14 |
| [bmWbq4TX](https://lichess.org/game/bmWbq4TX) | white | C47 Four Knights Game: Scotch Variation Accepted | -7.96 |
| [xD2Gx6yt](https://lichess.org/game/xD2Gx6yt) | black | E00 Catalan Opening | -2.04 |
| [laKGFH5u](https://lichess.org/game/laKGFH5u) | black | B12 Caro-Kann Defense: Advance Variation | -1.40 |
| [68gzlUU8](https://lichess.org/game/68gzlUU8) | black | B54 Sicilian Defense: Modern Variations, Main Line | -1.41 |
| [7Rfw9SWU](https://lichess.org/game/7Rfw9SWU) | black | B12 Caro-Kann Defense: Advance Variation, Short Variation | -5.52 |
| [Atker5AT](https://lichess.org/game/Atker5AT) | black | D07 Queen's Gambit Declined: Chigorin Defense | -1.44 |

## Recommended Next Probes

First replay the tactical, perpetual-check and rook-ending gates with books disabled and full history retained. Compare Coach at increasing fixed depths and nodes before choosing search versus evaluation candidates. Audit provenance of the repeated opening lines separately before changing opening weights. Do not tune against a single SF move where alternatives are near-tied, and do not merge the held draw fixes as a shortcut: this sample does not show them recovering points.

No raw PGN, analysis runner, engine edits, release assets, or changes on another branch are included in this commit. This report and its test set are the complete deliverables.
