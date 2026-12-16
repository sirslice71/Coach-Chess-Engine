# Coach 1.0.1

Coach 1.0.1 is a process-lifecycle patch release. Its chess search,
evaluation, time management, and playing strength are unchanged from 1.0.0.

## CCRL Blitz Result

CCRL subsequently rated Coach 1.0.1 at **1604 +/- 26** at 2 minutes plus a
1-second increment. The initial 506-game sample produced 217 wins, 202 losses,
and 87 draws for a 51.5% score. As of mid-December 2026, after 390 additional games (896 in total), CCRL lists it
at **1597**.

## Fixed

- Coach now exits after receiving the UCI `quit` command when Arena keeps the
  engine's stdin pipe open.
- The Windows executable and compact Node.js package both include the fix.

## Verification

- UCI and process-lifecycle suite passed 49/49 tests.
- The Windows executable passed 20 repeated Arena-style open-pipe shutdown
  cycles.
- The Windows executable passed 8 concurrent search-then-shutdown cycles.
- The compact Node.js bundle passed 20 concurrent open-pipe shutdown cycles.

## Downloads

- `Coach-1.0.1.exe`
- `Coach-1.0.1-node.zip` (optional compact Node.js distribution)
- `Coach-1.0.1-node.zip.sha256`
- `README.txt`
- `SHA256SUMS.txt`

## Known Limitations

- Search is synchronous, so `stop` cannot interrupt an active search.
- Coach is single-threaded and does not expose a `Threads` option.
- The executable is not code-signed.
