# loss_miner v0.6

Mines NNUE training positions from fastchess PGNs: positions where Coach (engine name starting with --engine-prefix) judged the position very differently from a UCI reference engine such as Stockfish, plus up to 4 plies of lead-in (both sides). Skips book moves, mates, positions in check, the first 8 plies, and positions where the reference's best move is a capture. Deduplicated by FEN.

Checked on Linux (Dec 19): cargo test 5/5 pass, clippy -D warnings clean, end-to-end run with a stub UCI engine and --jobs 2.

## Build (Windows)
    cargo build --release

## Example
    .\target\release\loss_miner.exe --pgn games.pgn --engine-prefix new- --engine C:\path\to\stockfish.exe --depth 12 --jobs 8 --threads 1 --min-gap 150 --min-wp-gap 0.15 --max-positions 250000 --out mined_losses.txt

## Output
    <FEN> | <reference score, White's view, cp, clamped to +/-2000> | <result, White's view: 1.0 / 0.5 / 0.0>

## Summary fields
games_read, positions_kept, max_positions_reached, avg_cp_gap, engine_restarts, skipped_no_coach_eval (no numeric evals on Coach's moves), skipped_bad (bad FEN/SAN or failed reference eval).

## Turning points (v0.6, Claude)

    loss_miner --turning-points --pgn-dir <folder> [--pgn <file>]... --engine <stockfish.exe>
               [--coach-prefix coach] [--coach-prefix clocklead-] [--quick-nodes 150000]
               [--deep-nodes 3000000] [--jobs 8] [--hash 64] [--csv turning-points.csv]
               [--epd turning-points.epd] [--summary summary.txt] [--max-games N] [--blunder-drop 0.15]

For every game a Coach engine (name starting with a --coach-prefix, case ignored) lost to a
non-Coach engine, the reference engine scores each position from Coach's first non-book move to
the end at --quick-nodes. The Coach move with the largest fall in Coach's expected score (a
logistic with a 250 cp scale, for Stockfish 19's normalised scores) is the turning point, chosen
among moves where Coach still had an expected score of at least 0.2. That move is scored again at
--deep-nodes, with the reference's best move.

CSV columns: file, game, round, coach, opponent, coach_color, ply, move_number, phase, fen,
played_san, played_uci, sf_best_san, sf_best_uci, sf_before_coach_view, sf_after_coach_view,
expected_before, expected_after, expected_drop, kind, coach_time_left_s, coach_time_used_s,
coach_own_score. Kind: blunder (drop >= --blunder-drop), gradual, no clear mistake (the reference
agrees with the move or the drop is under 0.05), lost before Coach's first move. Coach's clock
is rebuilt from the TimeControl tag and the per-move times fastchess writes ("{+0.31/14 0.212s}").
The EPD set holds the blunder and gradual positions, with the reference's move as bm.
check.pgn files (2-game clock checks) are skipped. coach4/pack/run_loss_mining.ps1 runs it on
Sir's PC.
