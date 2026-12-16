use coach_engine::coach2_eval::{foundation, taper_symmetric, ENDGAME, MIDGAME};
use cozy_chess::Board;
use std::process::ExitCode;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--tables"] {
        println!("piece\tsquare\tmidgame\tendgame");
        for (piece, mid) in MIDGAME.iter().enumerate() {
            for (square, &value) in mid.iter().enumerate() {
                println!("{piece}\t{square}\t{}\t{}", value, ENDGAME[piece][square]);
            }
        }
    } else if args == ["--rounding"] {
        println!("numerator\tsymmetric");
        for n in -960..=960 {
            println!("{n}\t{}", taper_symmetric(n, 0, 1));
        }
    } else {
        if args.is_empty() {
            return Err("usage: coach2-eval-lab FEN | --tables | --rounding".into());
        }
        let board: Board = args.join(" ").parse().map_err(|_| "invalid FEN")?;
        let result = foundation(&board);
        println!("raw_material\tminor_imbalance\tmaterial\tmidgame\tendgame\tphase_units\tphase\tpiece_squares");
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            result.raw_material,
            result.minor_imbalance,
            result.material,
            result.midgame,
            result.endgame,
            result.phase_units,
            result.phase,
            result.piece_squares
        );
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
