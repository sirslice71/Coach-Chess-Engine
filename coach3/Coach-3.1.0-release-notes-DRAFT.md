# Coach 3.1.0 - DRAFT / NOT RELEASED

Status: HOLD. Do not tag or publish until the king-safety 60+0.6 pack passes and Sir explicitly authorizes tagging.

## Changes

- King safety from bbfcf8405cce16444084eaf9fc1c2ed73fb43300 is enabled by default.
- Playing defaults include the released pawn correction history plus king safety. KingSafety=false remains available.
- TimeManagerV2 stays off. OpeningVariety is unchanged.
- No non-pawn correction history or G2 mate guard is included.
- Default cargo run selects coach2-uci; the independent foundation binary remains available explicitly.
- PGO parity builds explicitly disable default features so they cannot accidentally inherit king safety.

## Match Gate - Pending

| Test | Result | Release decision |
|---|---|---|
| King safety vs pawn correction, 60+0.6, 1,500 games | **[PENDING: Sir's running pack; insert W-D-L, score, Elo and error margin]** | **[PENDING PASS]** |
| Sir's explicit authorization to tag 3.1.0 | **[NOT GIVEN]** | HOLD |

Non-pawn half weight was rejected separately: 49.07% near miss at 10+0.1, then 47.7% (-16.0 +/- 14.2 Elo) at 60+0.6, 1,500 games. It is not part of this RC.

## STS Diagnostic

Original-point STS 1-15, 1,500 positions, maximum 15,000 points; Hash 16, one thread, fresh game per position. Exact KS pack source bbfcf84 vs published v3.0.0.

| Limit | Released 3.0.0 points | King safety points |
|---|---:|---:|
| 1 second, repeat 1 | 9,704 | 9,951 |
| 1 second, repeat 2 | 9,689 | 9,964 |
| Depth 10, both identical repeats | 9,562 | 9,857 |

Source: https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50247447780 . This is a tactical/strategic suite diagnostic, not an Elo estimate. The 1,500-game pack rule still decides.

## RC Verification - Pending

- PASS: full unfiltered cargo test in default, pawn-only, plain-parity and bare builds; default 215 / pawn-only 209 / plain-parity 209 / bare 146, zero failures. Numerical released snapshots unchanged. Full-suite CI 50322041341; details in results/rc/full-tests.json and results/rc/SNAPSHOT-CHANGES.md.
- PASS: default PGO x86-64-v3 matches the exact KS pack with KingSafety=true on all 37 corpus rows + 20 frozen STS positions, requested depth 10: identical moves, scores, nodes, completed depth and legal PVs. PGO also matches ordinary defaults, and explicit KS-off matches the pack off. CI 50323048650; raw evidence in results/rc/.
- No tag, release, version promotion or protected-branch changes are authorized by this draft. Version metadata remains at the frozen base until a separately authorized release preparation.
