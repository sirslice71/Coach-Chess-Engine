# Frozen-release tactical / strategic diagnostic

## Bottom Line

KS improved STS at both limits and in both timed repeats. NPH improved more modestly. G2 was slightly ahead at depth 10 but below release in both timed repeats. This is not an Elo estimate or acceptance decision: the 1,500-game pack rule still decides.

Only STS ran. WAC2018 was skipped under the requested permission gate: no explicit suite licence was verified and no approved data file obtained. No WAC-300 substitution was made.

## One Second

STS maximum: 15,000 points across 1,500 positions. Solved = bestmove in bm and not am; native partial points are the primary metric. Columns show repeat 1 / repeat 2.

| Engine | Points | % maximum | Delta vs release | Solved |
|---|---:|---:|---:|---:|
| release | 9704 / 9689 | 64.69 / 64.59 | 0 / 0 | 775 / 777 |
| KS | 9951 / 9964 | 66.34 / 66.43 | 247 / 275 | 810 / 811 |
| NPH | 9924 / 9856 | 66.16 / 65.71 | 220 / 167 | 796 / 789 |
| G2 | 9680 / 9608 | 64.53 / 64.05 | -24 / -81 | 780 / 769 |

Point spreads between timed repeats: release 15, KS 13, NPH 68, G2 72. Hosted hardware, scheduling and time cutoffs affect these observations; no confidence interval or speed claim is inferred.

## Depth 10

| Engine | Points (both repeats) | % maximum | Delta vs release | Solved (both repeats) |
|---|---:|---:|---:|---:|
| release | 9562 | 63.75 | 0 | 755 |
| KS | 9857 | 65.71 | 295 | 794 |
| NPH | 9630 | 64.20 | 68 | 762 |
| G2 | 9591 | 63.94 | 29 | 761 |

All 6,000 depth repeat-pairs matched exactly for move, cp/mate score, depth, nodes, solved, points and returned legal PV. A legal PV is not a claim that every PV ends in mate.

**Node pass: unsupported by v3.0.0.** All four actual binaries reject `go nodes 200000` with an unsupported info string and `bestmove 0000`; those were not counted as failed tactics. Per Sir, depth 10 replaces the deterministic node pass. The release was not modified.

## Per-theme Points

Each of the 15 themes has 100 positions and maximum 1,000 points. Upstream theme 3 uses two word-order spellings; they are combined by STS version number, with both original labels retained in themes.json. Raw rows retain the original spelling. Timed cells are repeat 1 / repeat 2; depth cells match across repeats.

### One Second

| Theme | release | KS | NPH | G2 |
|---|---:|---:|---:|---:|
| STS(v1.0) Undermine | 726 / 720 | 750 / 750 | 735 / 715 | 702 / 692 |
| STS(v2.2) Open Files and Diagonals | 577 / 587 | 588 / 589 | 581 / 571 | 560 / 550 |
| STS(v3.0) Knight Outposts/Centralization/Repositioning | 588 / 564 | 619 / 609 | 598 / 589 | 604 / 586 |
| STS(v4.0) Square Vacancy | 628 / 626 | 703 / 693 | 629 / 622 | 606 / 622 |
| STS(v5.0) Bishop vs Knight | 723 / 720 | 699 / 706 | 734 / 744 | 749 / 754 |
| STS(v6.0) Recapturing | 778 / 778 | 797 / 797 | 767 / 767 | 787 / 777 |
| STS(v7.0) Offer of Simplification | 617 / 622 | 650 / 650 | 643 / 643 | 645 / 635 |
| STS(v8.0) AKPC | 549 / 554 | 570 / 573 | 577 / 588 | 564 / 559 |
| STS(v9.0) Advancement of a/b/c pawns | 585 / 584 | 570 / 570 | 593 / 593 | 584 / 584 |
| STS(v10.0) Simplification | 709 / 709 | 710 / 707 | 712 / 712 | 717 / 723 |
| STS(v11.0) King Activity | 596 / 585 | 584 / 587 | 618 / 618 | 519 / 509 |
| STS(v12.0) Center Control | 710 / 711 | 694 / 690 | 688 / 668 | 680 / 690 |
| STS(v13.0) Pawn Play in the Center | 675 / 678 | 707 / 709 | 706 / 713 | 691 / 658 |
| STS(v14.0) 7th Rank | 719 / 718 | 757 / 756 | 774 / 754 | 722 / 718 |
| STS(v15.0) AT | 524 / 533 | 553 / 578 | 569 / 559 | 550 / 551 |

### Depth 10

| Theme | release | KS | NPH | G2 |
|---|---:|---:|---:|---:|
| STS(v1.0) Undermine | 712 | 740 | 722 | 701 |
| STS(v2.2) Open Files and Diagonals | 592 | 564 | 577 | 574 |
| STS(v3.0) Knight Outposts/Centralization/Repositioning | 564 | 625 | 575 | 572 |
| STS(v4.0) Square Vacancy | 642 | 689 | 648 | 642 |
| STS(v5.0) Bishop vs Knight | 742 | 692 | 746 | 755 |
| STS(v6.0) Recapturing | 769 | 792 | 774 | 769 |
| STS(v7.0) Offer of Simplification | 592 | 612 | 619 | 610 |
| STS(v8.0) AKPC | 541 | 579 | 513 | 531 |
| STS(v9.0) Advancement of a/b/c pawns | 523 | 571 | 565 | 533 |
| STS(v10.0) Simplification | 683 | 701 | 664 | 696 |
| STS(v11.0) King Activity | 546 | 551 | 507 | 545 |
| STS(v12.0) Center Control | 701 | 719 | 685 | 681 |
| STS(v13.0) Pawn Play in the Center | 682 | 712 | 725 | 682 |
| STS(v14.0) 7th Rank | 747 | 726 | 749 | 752 |
| STS(v15.0) AT | 526 | 584 | 561 | 548 |

## Differing Positions

`differences.json`: all 3,063 candidate-vs-release differing observations across both passes and repeats, including FEN, moves, points and solved flags. `solved-gains-losses.json`: exact STS IDs solved only by each candidate and only by release for every pass/repeat. These are not WAC results. `raw/`: 32 JSONL shards, all 24,000 searches.

| Pass | Candidate | Candidate-only solved R1 / R2 | Release-only solved R1 / R2 |
|---|---|---:|---:|
| time | KS | 129 / 135 | 94 / 101 |
| time | NPH | 92 / 88 | 71 / 76 |
| time | G2 | 37 / 30 | 32 / 38 |
| depth | KS | 141 / 141 | 102 / 102 |
| depth | NPH | 80 / 80 | 73 / 73 |
| depth | G2 | 20 / 20 | 14 / 14 |

## Method and Binaries

Branch base: `c9578b6a66c74c3d269db01d9be2b978589b0379`. Tested diagnostic source: `134d41b3ecda77184f3c92953da00b187c281983`.

Exact existing Windows PGO x86-64-v3 pack binaries (Rust 1.100.1, no PEXT) were reused, not retrained. Actual identities, SHA-256s, options, original pack run IDs and capability wire transcripts are in `manifest.json`.

| Engine | Engine source | Build feature / runtime setting | Source run |
|---|---|---|---|
| release | c9578b6a66c74c3d269db01d9be2b978589b0379 | coach3-corrhist | Published v3.0.0 asset |
| KS | bbfcf8405cce16444084eaf9fc1c2ed73fb43300 | coach3-corrhist,coach3-king-safety; KingSafety=true | 50181314430 |
| NPH | 655af3c98719c7b10204dfb2095442bec8ce197e | corrhist-nonpawn-half | 50202750259 |
| G2 | e42696937ad5dcb3ccb85b79022ccf6de9a0defb | corrhist-mateguard-medium | 50244031557 |

Hash 16 MB, intrinsic one-thread search (no Threads option advertised), OpeningVariety=false, TimeManagerV2=false where present; other defaults unchanged. Python 3.12, `chess==1.11.2` (python-chess UCI driver). A unique game identity and captured outbound command assert `ucinewgame` before every position. Exactly `go movetime 1000` or `go depth 10`; release overhead/safety deductions remain unchanged, so a nominal 1-second request need not consume exactly 1,000 ms internally. One sequential engine search per runner; 16 shards/pass, at most eight active jobs, reversed engine order on repeat two. Every bestmove and returned PV was legally replayed. No games, crashes, illegal moves, illegal PV moves or incomplete searches.

## Suite Source and Permission

- Exact file: `STS1-STS15_LAN_v3.epd` (original points, not rescored v4/v5 or reduced v6).
- Immutable URL: https://raw.githubusercontent.com/fsmosca/STS-Rating/4e36977090c3a93ea57d5f34e13e42df422634d3/STS1-STS15_LAN_v3.epd
- SHA-256: `d7a33ae6cf2fb5f3f18ef1b904cca07dce2cd0458edcf60644f59d4d9e28c07b`.
- Upstream MIT notice: https://raw.githubusercontent.com/fsmosca/STS-Rating/4e36977090c3a93ea57d5f34e13e42df422634d3/LICENSE; retained as `STS-Rating-LICENSE.txt`. Upstream README credits Dann Corbit and Swaminathan. This records the distribution's licence, not a new legal ruling about historical games.
- All 1,500 EPD rows passed legality and c0 SAN/points vs c8/c9 LAN/points checks, maximum 10 points each. Data are fetched reproducibly, not recopied into this repository.
- WAC author source: https://talkchess.com/viewtopic.php?t=67469 . Thread name `WACSilver200.epd`; initially 201 positions, then corrected to 200. No explicit reusable-data licence verified; skipped. No approved suite file was obtained, so its file SHA-256 is **unavailable**, not the separately recorded source-page hash. There are no WAC counts or gain/loss claims.

## Time and CI

Workflow elapsed: 4055 seconds (67m 35s), including preparation, queueing and uploads. Summed driver-measured engine.play wall time: 11388.86 seconds timed + 7714.03 seconds depth = 19102.90 seconds. Parallel jobs overlap; this is not an NPS benchmark.

Slowest depth shard: 1,959.953 seconds, 1,954.236 seconds inside its 744 engine.play calls, maximum individual search 11.610 seconds. It was an expensive shard, not a single hung search.

[Benchmark CI (green)](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50247447780). [Four parser tests (green)](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50247659894): partial credit, promotion SAN with an equals sign, am overriding bm, duplicate IDs.

CI summary's `differentPositions` counts repeat-1 observations only (1,525); the committed expanded differences list includes both repeats (3,063). No engine source, default, protected branch or v3.0.0 tag changed. The 1,500-game pack rule still decides.

Committed-data revalidation: [green run 50258296869](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50258296869), tested commit 4ae23e0ec0c89ad5b918554148845d6c37d1f8dd. Independently re-downloaded/hash-checked STS, recomputed every score, replayed all bestmoves/PVs, validated all 6,000 exact depth pairs, both-repeat difference and gains/losses lists, and all 15 normalized 100-position themes. Four parser tests also passed. No engine executed during this revalidation.
