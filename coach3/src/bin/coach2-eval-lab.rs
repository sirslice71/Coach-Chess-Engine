use coach_engine::coach2_eval::{
    bishop_pair, endgame_scale, foundation, king_terms, mobility, taper_js, taper_symmetric,
    ENDGAME, MIDGAME,
};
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
    } else if args == ["--rounding-js"] {
        println!("numerator\tjavascript");
        for n in -960..=960 {
            println!("{n}\t{}", taper_js(n, 0, 1));
        }
    } else if args.first().map(String::as_str) == Some("--scale") {
        if args.len() < 3 {
            return Err("--scale requires raw total and FEN".into());
        }
        let raw: i32 = args[1].parse().map_err(|_| "invalid raw total")?;
        let board: Board = args[2..].join(" ").parse().map_err(|_| "invalid FEN")?;
        let scale = endgame_scale(&board, raw);
        println!("endgame_scale\tscaled_total");
        println!("{scale}\t{}", i64::from(raw) * i64::from(scale) / 64);
    } else if args.first().map(String::as_str) == Some("--components") {
        let board: Board = args[1..].join(" ").parse().map_err(|_| "invalid FEN")?;
        let f = foundation(&board);
        let k = king_terms(&board, f.phase);
        let m = mobility(&board);
        println!("raw_material\tminor_imbalance\tmaterial\tmidgame\tendgame\tphase_units\tphase\tpiece_squares\twhite_material\tblack_material\tking_castled\tpawn_shield\tking_safety\tmop_up\tking_total\tbishop_pair\tmob_knights\tmob_bishops\tmob_rooks\tmob_queens\tmob_total");
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            f.raw_material,
            f.minor_imbalance,
            f.material,
            f.midgame,
            f.endgame,
            f.phase_units,
            f.phase,
            f.piece_squares,
            f.white_material,
            f.black_material,
            k.castled,
            k.pawn_shield,
            k.safety,
            k.mop_up,
            k.total,
            bishop_pair(&board, f.phase),
            m.knights,
            m.bishops,
            m.rooks,
            m.queens,
            m.total
        );
    } else if args.first().map(String::as_str) == Some("--mobility") {
        let board: Board = args[1..].join(" ").parse().map_err(|_| "invalid FEN")?;
        let m = mobility(&board);
        println!("knights\tbishops\trooks\tqueens\ttotal");
        println!(
            "{}\t{}\t{}\t{}\t{}",
            m.knights, m.bishops, m.rooks, m.queens, m.total
        );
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
