# Coach lc0 labels

Use Windows with Python 3.10+ and the system curl.exe. These commands wait
for the shared history lock and three idle minutes. The nonstop loop holds
the lock until it stops. Neither command stops the loop or starts training.

    python -B -u G:\coach4-lc0-labels\coach4\lc0\run.py check --prepare

On first use this downloads the approved [Windows CUDA 12 ZIP](https://github.com/LeelaChessZero/lc0/releases/tag/v0.32.1)
and [T3 distill2 03477500](https://lczero.org/play/networks/bestnets/) under
G:\nnue-data\lc0-0.32.1-t3. It verifies the GitHub archive digest and the
executable and weight digests measured on hosted CI. No system install.
The net page did not specify a weight licence or SHA-256.

The check recognizes both Dec 20 CSV hashes under G:\nnue-data\leela-scale-audit.
It uses the original 412 rows in 13 held-out chunks and reproduces the V1
4.173469 pp native Q RMS before testing. V2 measured 4.090065 on this metric.
It compares the rounded, capped 1- and 100-node labels using the same
inverse conversion. A clear improvement requires RMS below 4.17 and the
one-sided 95% upper bound on the paired difference below zero, resampling
whole chunks 2,000 times. The check times the same 10,000 self-play rows
with one and two processes. Estimates exclude setup, hashing and final I/O.
Read G:\nnue-data\lc0-check.json. The check never starts a full relabel.

    python -B -u G:\coach4-lc0-labels\coach4\lc0\run.py full

Requires a clear 100-node result. The fastest successful configuration
scores every finished uniform V2 raw400 pool under selfplay-relabel.
The source remains read-only. No binpack is opened. Restart with the same
command. Checksummed blocks of 512 Q values live in selfplay-lc0\.pending.
Only complete assembled directories appear as pools in selfplay-lc0.
Changed inputs, broken committed blocks or conflicting outputs stop the job.
An interrupted block may be evaluated again. Each row appears exactly once.

Classic lc0 v0.32.1 reports five decimal places in VerboseMoveStats.
Use the visited best move at 100 nodes and the root at one node. Both are
side-to-move values, negated for Black to obtain White Q. Contempt is disabled,
DrawScore and WDLCalibrationElo are zero. Use the producer formula and round
half away from zero, capped at +/-2500. The legacy stockfish_cp_white column
is the training score slot. Raw Stockfish evidence, disagreement diagnostics,
weights, order, results and keys remain as recorded. q-white.txt holds Q.
The trainer gate checks the original V2 pool and every projected row.

loop-config-lc0.json adds ft3-lc0 and ft3-score-lc0 to the existing rotation
and points at this checkout. Use it only at a cycle boundary after the check
and relabel. Its lc0 recipes create the usual V2 pool before refreshing lc0
copies, freeze only lc0 inputs and retain the existing share and pass limits.
