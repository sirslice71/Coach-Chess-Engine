# Non-pawn correction history: opt-in experiment

## Bottom line
Implemented on codex/coach3-corrhist-nonpawn only, based on a8e16d72ffd8b10d40270cbf922f989484aa385e. No main/core branch, default feature, release, search logic, evaluation logic or time-management code was changed.

The feature-off pawn build matches unmodified base output byte-for-byte. Feature-on changes 3/37 best moves and uses 6.33% fewer main-search nodes in this fixed-depth corpus. This is not a speed or strength claim. No games or SPRT have been run.

## Implementation
- Cargo feature corrhist-nonpawn implies coach3-corrhist and is off by default.
- Two independent non-pawn tables: one per piece colour, each also banked by side to move; 16,384 i32 entries per bank.
- Keys hash that colour's knight, bishop, rook, queen and king type-specific bitboards; all pawns and the opponent's pieces are excluded.
- Same update eligibility and learner math as the existing pawn table: search score minus raw evaluation; grain 256; depth weight (depth+1) clamped 1..16; denominator 256; truncation toward zero; each table limited to +/-64 cp.
- Sum three separately truncated corrections at full weight. Combined limit +/-192 cp, versus +/-64 cp with pawn only. Correlated tables may overcorrect; weights are not tuned.
- Adds 256 KiB table storage (384 KiB total). Hashes are calculated on demand, not maintained in board state, so node reduction does not demonstrate higher throughput.
- Existing new-game/Hash-reset lifecycle clears all tables. Search hooks and eligibility are unchanged.
- No optional minor/material table; no new external dependencies.
- Engine implementation changes are limited to coach3/src/coach2_search/corrhist.rs and the Cargo feature. Other changes are build, CI, tests and evidence.

## Verification
Tested source commit: b6b7797a167aa5738e2e2306f2efa4720a4fd265.
GitHub Actions run: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50185079878 (success; verify and nonpawn-diagnostic).
- cargo fmt and strict Clippy pass, including feature-on lint.
- 1,291 Rust test executions pass across CI configurations (not 1,291 unique tests). All seven correction-history unit tests run with the new feature, including five new table/key/arithmetic/reset tests.
- Existing standard and PGO parity gates unchanged and pass: 37 search rows, 815 clock rows, 327 UCI rows and 280 virtual-clock rows, alongside the existing evaluation, move legality and boundary checks.
- Dedicated unmodified-a8e16d7 pawn control versus current pawn/off comparison: exact stdout bytes for 37 search, 815 clock and 280 virtual-clock rows. This covers full emitted results, including nodes, root values, scores and PVs.
- Both PGO x86-64-v3 variants reproduce their respective ordinary release search output byte-for-byte. Pawn-only PGO also matches clock/virtual-clock bytes.
- Python build-route tests pass; default/--corrhist routes are preserved; new feature implications and isolated variant names are checked.
- Independent python-chess legality replay passes for best moves, root move lists and full PVs in all 37 off/on search rows.
- Feature-on is intentionally not required to match frozen pawn/Coach2 scores. An initial broad feature-on test invocation exposed the expected telemetry score change (first start row 63 -> 60 cp); the frozen test was not changed or skipped in the original/default/pawn CI. Feature-on table tests are selected separately from unchanged frozen-score tests. No old oracle/threshold was rebaselined.
- An earlier green run on f6e39d663635a7fe406d63f53e319b0fc1566af1 produced exactly the same 37 diagnostic rows; final run additionally executes all five new non-pawn tests. Earlier failed runs were formatter/harness-scope corrections, not waived engine failures.

## Fixed-depth diagnostic
Search jobs SHA-256: 3b3bb2e2e01f233994e1f7c1362789312f6e0608eae816eee046d60187110f3c.
Positions use existing corpus depths: start/history rows depth 6, endgame rows depth 8.
Main-search nodes: 2,415,735 -> 2,262,876 (-6.3276%).
Leaf nodes: 2,999,770 -> 2,813,567 (-6.2072%).
Combined main + leaf: 5,415,505 -> 5,076,443 (-6.2609%).
Best moves changed in 3 rows; scores changed in 21. The table reports the engine's native score convention, not an independent reference evaluation.

| Position | Depth | Pawn nodes | Non-pawn nodes | Pawn best | Non-pawn best | Pawn score | Non-pawn score |
| --- | ---: | ---: | ---: | --- | --- | ---: | ---: |
| start-d6 | 6 | 16466 | 18242 | e2e4 | e2e4 | 4 | 15 |
| hist-g11_0 | 6 | 4859 | 4865 | c1d1 | c1d1 | -676 | -676 |
| hist-g11_1 | 6 | 12168 | 11954 | h3f2 | h3f2 | 335 | 335 |
| hist-g11_2 | 6 | 17049 | 19648 | c2c3 | c2c3 | -70 | -64 |
| hist-g11_3 | 6 | 6428 | 6428 | c4b5 | c4b5 | 525 | 525 |
| hist-g11_4 | 6 | 14408 | 14438 | c8b7 | c8b7 | -858 | -858 |
| hist-g11_5 | 6 | 20284 | 20622 | g2g3 | g2g3 | -701 | -702 |
| hist-g11_6 | 6 | 14584 | 28466 | b8d7 | a7a5 | -292 | -282 |
| hist-g11_7 | 6 | 9498 | 9636 | d6d5 | d6d5 | 99990 | 99990 |
| hist-g11_8 | 6 | 3581 | 3581 | e6f7 | e6f7 | 1069 | 1069 |
| hist-g11_9 | 6 | 23396 | 21246 | c2b2 | c2b2 | -2297 | -2308 |
| hist-g11_10 | 6 | 23475 | 23681 | a4a2 | a4a2 | -796 | -796 |
| hist-g11_11 | 6 | 2335 | 2335 | b4e4 | b4e4 | -1363 | -1363 |
| hist-g11_12 | 6 | 21974 | 23773 | a1f1 | a1f1 | 36 | 38 |
| hist-g11_13 | 6 | 16512 | 18404 | d2d3 | d2d3 | 16 | 15 |
| hist-g11_14 | 6 | 93161 | 93304 | a1e1 | a1e1 | 99993 | 99993 |
| hist-g11_15 | 6 | 2079 | 2079 | e1d1 | e1d1 | -1007 | -1007 |
| hist-g11_16 | 6 | 6508 | 5781 | a3b4 | a3b4 | 269 | 266 |
| hist-g11_17 | 6 | 10519 | 10713 | d1f3 | d1f3 | -367 | -367 |
| hist-g11_18 | 6 | 5408 | 5408 | g2g5 | g2g5 | 323 | 323 |
| hist-g11_19 | 6 | 17999 | 19687 | g4h4 | g4h4 | 1551 | 1553 |
| hist-g11_20 | 6 | 61028 | 12400 | f5f6 | f5f6 | -99992 | -1814 |
| hist-g11_21 | 6 | 7168 | 7168 | c6c7 | c6c7 | 99994 | 99994 |
| hist-g11_22 | 6 | 9544 | 10133 | f8b4 | f8b4 | -238 | -236 |
| hist-g11_23 | 6 | 15426 | 15436 | a6c4 | a6c4 | -777 | -777 |
| end-e1 | 8 | 97205 | 78711 | b1d2 | b1c3 | 616 | 686 |
| end-e2 | 8 | 62481 | 62178 | b5b8 | b5b8 | 594 | 595 |
| end-e3 | 8 | 116052 | 126698 | f1g2 | f1g2 | -1901 | -1944 |
| end-e4 | 8 | 297622 | 253278 | f3f2 | f3f2 | -538 | -540 |
| end-e5 | 8 | 63981 | 61545 | e7d6 | e7d6 | 587 | 588 |
| end-e6 | 8 | 137450 | 137306 | h7g6 | h7g6 | 99992 | 99992 |
| end-e8 | 8 | 77156 | 88253 | d1e3 | e5e6 | 1169 | 1255 |
| end-e9 | 8 | 39024 | 39955 | d5c6 | d5c6 | -412 | -412 |
| end-e10 | 8 | 376799 | 359668 | b2c3 | b2c3 | -2129 | -2125 |
| end-e11 | 8 | 389920 | 328357 | h5h4 | h5h4 | -2155 | -2166 |
| end-e12 | 8 | 150187 | 170647 | h1e4 | h1e4 | 1221 | 1259 |
| end-e13 | 8 | 172001 | 146852 | b6a5 | b6a5 | 412 | 460 |

The mate-horizon row hist-g11_20 deserves attention before acceptance: same move f5f6, but pawn-only score -99992 becomes -1814 with non-pawn correction. This diagnostic checks legality, not objective correctness or mate truth; fewer nodes here cannot be assumed beneficial. Preserve this row as a sentinel for the match/mining stage. No search or mate policy was altered to hide the difference.

## PGO and future match pack
Build from coach3/:
```powershell
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist
python scripts/build_pgo.py --cpu x86-64-v3 --corrhist-nonpawn
```

The old default and --corrhist routes are unchanged. The new switch implies pawn correction and isolates outputs under target/pgo-corrhist-nonpawn-*; PEXT routing remains supported. x86-64-v3 is CPU-specific.

Tested binaries: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50185079878/artifacts/17180751853 (coach3-nonpawn-pack-engines, expires 2027-01-17).
Raw diagnostic: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50185079878/artifacts/17181061942 (expires 2027-01-01).
The pack contains both PGO x86-64-v3 treatments, source SHA and build records; SOURCE-COMMIT.txt is b6b7797a167aa5738e2e2306f2efa4720a4fd265. Artifacts require GitHub access and expire; committed comparison.json preserves per-position diagnostics and binary/job hashes.

For the intended 1,500-game experiment, compare coach3-pawn-only-v3.exe against coach3-pawn-nonpawn-v3.exe, not the no-correction-history baseline. Use equal Hash and clocks, paired reversed-colour openings, OpeningVariety off for external starts, and distinct player names. The binaries retain the existing engine identity. No match was started and no Elo gain is claimed.

## Scope and integration
Hold this branch for Claude to merge/rebase after the pawn-default task. The new feature remains opt-in even if pawn correction is later made default. Do not promote non-pawn correction without playing-strength and throughput evidence. The report/evidence commit changes no tested source.
