# Coach 3.1.0

Coach is a native Rust UCI chess engine by Sir Slice (USA), developed with AI assistance. MIT licensed; built on cozy-chess's MIT bitboard/rules library.

## Changes from 3.0.0

- KingSafety is enabled by default: king-zone attacks, safe checking squares and open shelter files contribute a phase-scaled king-danger term.
- The released pawn correction history remains enabled. KingSafety=false is available for comparison.
- TimeManagerV2 remains off; OpeningVariety is unchanged.
- Non-pawn correction history and G2 mate guard are not included.

## King-Safety Match Gate

KS vs pawn correction, 1,500 paired-opening games at 60+0.6:

| W-D-L for KS | Score | Elo difference and error margin |
|---|---:|---:|
| {{KS60_WDL}} | {{KS60_SCORE}} | {{KS60_ELO}} |

## STS Diagnostic

Original-point STS 1-15: 1,500 positions, maximum 15,000 points, Hash 16, one thread, fresh game per position.

| Limit | Released 3.0.0 points | KS points |
|---|---:|---:|
| 1 second, repeat 1 | 9,704 | 9,951 |
| 1 second, repeat 2 | 9,689 | 9,964 |
| Depth 10, both identical repeats | 9,562 | 9,857 |

[Diagnostic CI](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50247447780). These are tactical/strategic suite results, not an Elo estimate; they do not replace the 1,500-game match gate.

## Verification

The KS-on RC passed 215 full-suite tests; pawn-only and plain-parity builds each passed 209, and the bare foundation passed 146. Its PGO build matched the exact original KS pack in moves, scores, nodes and legal PVs on 37 search-corpus rows plus 20 STS positions at requested depth 10.

[RC full suites](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50322041341) and [RC PGO verification](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50323048650). The versioned release-prep workflow reruns the full suites, checks 3.1.0 UCI identity and compares the new PGO executable with that frozen RC. Exact build/source hashes and CI provenance are included in its manifest.

## Download and Use

Coach-3.1.0.exe is the Windows 64-bit PGO x86-64-v3 build (AVX2-class CPU required; no PEXT-specific build). It is a native executable, not the older Node.js engine. Select it as a UCI engine in your chess GUI. SHA-256 and build/source provenance are recorded in the release-prep artifact manifest; the publisher also prints the executable SHA-256.

Thanks to Shallow Blue v2.0.0 for extensive early testing: https://github.com/GunshipPenguin/shallow-blue .
