# Self-play label audit (Dec 22)

Three read-only checks on the V2 self-play pools (G:\nnue-data\selfplay-relabel\*-leela-v2-raw400),
to find which self-play rows may be hurting the fine-tune before spending matches on slice tests.
Python 3 standard library only. Nothing here trains, plays matches or changes a pool.
Results go under G:\nnue-data\label-audit\.

| Script | When | What it shows |
|---|---|---|
| label_conflicts.py | Any time (light, safe beside matches) | Rows where Stockfish gives one side >= 150 cp but that side lost, or the game was drawn; by pool, score band, phase and ply. Writes conflict-rows.tsv for a later slice test. |
| deep_rescore.py | After the matches (16 Stockfish 19 processes) | 2,000 positions, stratified by band x phase, rescored at 5,000,000 nodes and compared with the 50,000-node labels on the V2 curve; which score predicts the result better. |
| net_drift.py | After the matches and deep_rescore | Best net, self3 and self0 scored by Coach's own net code against Leela's scores (Jan audit sample) and the deep Stockfish sample. |

How to read them:
- Many conflict losses or big-score draws, while the deep rescore agrees with the 50k labels:
  the labels are fine but results contradict them; try self-play rows score-only (WDL 0 for self-play), or drop the conflict rows.
- The deep rescore moves labels a lot (mean shift several points, many over 10) or predicts results much better:
  the 50k labels are the problem; rescore self-play deeper (200k nodes) or with lc0 / Stockfish WDL.
- Errors concentrated in one band or phase: drop or reweight just that slice in a slice test.
- net_drift: self3 further from Leela than self0 (test - control RMS > 0 on the Leela set) means self-play pulled the net away
  from Leela; closer to deep Stockfish but further from Leela points at a scale mismatch between the two sources.
