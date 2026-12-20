fn main() {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!(
            "Coach4 datagen: --net FILE or --best-net coach4/pack/BEST_NET.txt
--book 8moves_v3.pgn (or prepared .uci) --stockfish EXE --out DIR
--threads 18 --games 1000 --nodes 5000 --sf-nodes 50000 --hash 16 --seed INTEGER
--max-plies 512 --win-cp 1500 --win-plies 8 --draw-cp 10 --draw-plies 24
--adjudicate-after 80 --weight-disagreement --disagreement-cp 200
Run from the repository root. Book PGN uses python-chess; see coach4/datagen/README.md."
        );
        return;
    }
    if let Err(error) = coach_engine::datagen::Config::parse().and_then(coach_engine::datagen::run)
    {
        eprintln!("datagen: {error}");
        std::process::exit(1);
    }
}
