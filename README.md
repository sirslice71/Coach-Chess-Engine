# Coach

> Strong enough to compete. Smart enough to teach.

Coach is an open-source JavaScript chess engine built to play strong chess,
with a browser interface and UCI engine mode. The interface is still under
active development.

Open `index.html` in a modern browser to run the current interface. Engine code and detailed project documentation live under [`js/`](js/README.md).

## CCRL rating

Coach 1.0.1 is rated **1597** on the CCRL Blitz list at 2 minutes plus 1
second per move, updated in mid-December 2026 after 390 additional games (896 in total).
Its first rating, from 506 independently tested games (217 wins, 202 losses,
87 draws; 51.5%), was 1604 +/- 26. See the
[CCRL result breakdown](docs/ccrl-blitz-2026-12.md) and the
[current CCRL Blitz list](https://computerchess.org.uk/404/index.html).

## Acknowledgments

Coach's early development and strength testing relied heavily on
[ShallowBlue v2.0.0](https://github.com/GunshipPenguin/shallow-blue). Early
Coach versions rarely beat it; improving until Coach could score confidently
above 50% in matches against ShallowBlue became a personal development goal
for Coach author Sir Slice. Thank you to the ShallowBlue project for being a
valuable and consistent testing opponent.

## UCI engine mode

Coach can also run as a UCI engine.

- Direct Node.js entry: `node uci.js`
- Windows launcher: `coach-uci.cmd`
- Self-contained Windows release: `npm run build:ccrl` (creates `Coach-2.0.0.exe`)
- Compact Node.js release: `npm run build:ccrl:node` (creates a self-contained
  `Coach-2.0.0-node.zip` bundle; Node.js 18+ required)

Setup and current limitations are documented in [`js/docs/UCI.md`](js/docs/UCI.md).

## Project structure

- `assets/` — chess-piece artwork
- `config/` — runtime settings
- `js/core/` — board representation and chess primitives
- `js/engine/` — move generation, evaluation, and search
- `js/dev/` — diagnostics and Coach Lab
- `js/docs/` — architecture, roadmap, and development documentation
- `js/ui/` — browser interface
- `tests/` — regression tests

## Development

Read [`js/AGENTS.md`](js/AGENTS.md) before making significant changes. Coach prioritizes correctness, reliability, architecture, measurability, performance, playing strength, and explainability—in that order.

### Tests

Run a single test file with Node's built-in test runner:

```cmd
node --test tests\engine_regressions.test.mjs
```

Run every test file on Windows:

```cmd
run-tests.cmd
```

Deep historical search sentinels in `tests\engine_regressions.test.mjs` are skipped by default. Enable them only for intentional long-running checks:

```cmd
run-slow-tests.cmd
```

To run only matching slow sentinels, pass a Node test-name pattern:

```cmd
run-slow-tests.cmd root-score shape
```

To run only matching position labels inside the slow snapshot sentinels, use `/position`:

```cmd
run-slow-tests.cmd /position Kd4
```
