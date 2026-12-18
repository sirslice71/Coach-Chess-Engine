# Complete correction-history suite check

Fix commit: `ecbfdb1dc04ee5d8d16732bd38d9ccbc9731fbc0`.

Only the release-only virtual-clock score snapshot is excluded when `coach3-corrhist` is enabled, matching its sibling parity snapshots. Runtime search and defaults are unchanged.

| Feature | Full-suite passed | Failed | Filtered |
|---|---:|---:|---:|
| coach3-corrhist | 200 | 0 | 0 |
| corrhist-nonpawn-half | 207 | 0 | 0 |
| corrhist-nonpawn | 207 | 0 | 0 |

All three ran the unfiltered `cargo test --release --locked --no-default-features --features <feature>`, `cargo fmt --all --check` and all-target Clippy with `-D warnings`, Rust 1.100.1.

[Successful full-suite CI](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50246964727).

The comparison.json testedCommit was corrected to 655af3c98719c7b10204dfb2095442bec8ce197e. All 37 pawn/full rows (best move, score, nodes, leafNodes) were cross-checked against the existing weight-comparison.json explicitly recorded at that commit: zero differences. Original workflow and executable hashes remain historical provenance, not a claim those old executables were rebuilt at 655af3c.

No protected branch, release tag or runtime engine code was changed.

The existing [Coach 3 Correctness workflow](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50246964590) also completed successfully at fix commit ecbfdb1dc04ee5d8d16732bd38d9ccbc9731fbc0. No additional source changes were required.
