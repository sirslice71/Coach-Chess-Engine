# Coach 3.0 Development Boundaries

Current objective: [CONTINUOUS-GOAL.md](CONTINUOUS-GOAL.md). Released Coach2.0.0
is the pinned functional reference;prioritize parity before unrelated tuning.
Follow [COLLABORATION-BRIEFS.md](COLLABORATION-BRIEFS.md) for ownership boundaries.

- This is an independent development repository, not Coach 2.0's working tree.
- Do not edit Coach Current, Muse's files, active bots, or external match runs.
- Do not port experimental Coach 2.0 changes until its accepted baseline is known.
- Credit cozy-chess / cozy-chess-types for the MIT bitboard/rules foundation.
- Do not copy or line-by-line translate incompatible-licensed engine code or
  import network weights without an explicit licensing/provenance decision.
- Keep independent search, time management, evaluation and native optimizations
  separate so their correctness and performance can be measured independently.
- Run scripts/verify.ps1 after changes. Do not waive failed tests silently.
- Record release-mode benchmarks separately from perft and playing-strength
  evidence. Perft throughput and depth labels are not Elo measurements.
- No commits, remotes, pushes, releases, or version promotion without a request.
- Native/PEXT executables are local CPU-specific experiments, not generic builds.
