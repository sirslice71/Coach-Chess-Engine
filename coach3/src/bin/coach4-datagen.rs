fn main() {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!(
            "Coach4 datagen (run from repo root)
--net FILE or --best-net coach4/pack/BEST_NET.txt
--book 8moves_v3.pgn (or prepared .uci) --stockfish STOCKFISH19_EXE
--out NEW_DIR or --resume EXISTING_DIR
--threads 18 --games 1000 --nodes 5000 --sf-nodes 50000 --hash 16 --seed INTEGER
--minutes MINUTES --max-positions TOTAL_UNIQUE --bench 5 --pgn FILE
--max-plies 512 --win-cp 1500 --win-plies 8 --draw-cp 10 --draw-plies 24
--adjudicate-after 80 --weight-disagreement --no-weight --disagreement-wdl 10 --label-scale 1
Audit: --leela-scale-audit FILE --positions 2000 --audit-workers 4 --audit-out DIR
Limits and Ctrl+C stop new games, then drain and mark COMPLETE.
Minutes/bench exclude startup. In-flight games can overshoot the position cap.
See coach4/datagen/README.md."
        );
        return;
    }
    if let Err(error) = coach_engine::datagen::run_cli() {
        eprintln!("datagen: {error}");
        std::process::exit(1);
    }
}
