use coach_engine::coach2_eval::{
    bishop_pair, endgame_scale, evaluate, foundation, king_terms, mobility, taper_js,
    taper_symmetric, ENDGAME, MIDGAME,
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
    } else if args.first().map(String::as_str) == Some("--full") {
        let board: Board = args[1..].join(" ").parse().map_err(|_| "invalid FEN")?;
        let e = evaluate(&board);
        let (o, p, k, w, m, t) = (
            e.opening, e.position, e.king, e.pawns, e.mobility, e.tactics,
        );
        let fields: [(&str, i32); 46] = [
            ("material.total", e.foundation.material),
            ("opening.centerOccupation", o.center_occupation),
            ("opening.development", o.development),
            ("opening.bishopFreedom", o.bishop_freedom),
            ("opening.queenDiscipline", o.queen_discipline),
            ("opening.castlingLiveReadiness", o.castling.live_readiness),
            (
                "opening.castlingCompleteHistory",
                o.castling.complete_history,
            ),
            ("opening.castlingAbortedHistory", o.castling.aborted_history),
            (
                "opening.castlingHistoricalTotal",
                o.castling.historical_total,
            ),
            ("opening.castlingUrgency", o.castling.total),
            ("opening.tempo", 0),
            ("opening.coordination", o.coordination),
            ("opening.total", o.total),
            ("position.pieceSquares", p.piece_squares),
            ("position.activity", p.activity),
            ("position.space", 0),
            ("position.openFiles", p.open_files),
            ("position.bishopPair", p.bishop_pair),
            ("position.rookConnection", p.rook_connection),
            ("position.outposts", p.outposts),
            ("position.total", p.total),
            ("king.castled", k.castled),
            ("king.pawnShield", k.pawn_shield),
            ("king.safety", k.safety),
            ("king.mopUp", k.mop_up),
            ("king.total", k.total),
            ("pawns.passed", w.passed),
            ("pawns.promotionDanger", w.promotion_danger),
            ("pawns.stopperQuality", w.stopper_quality),
            ("pawns.advance", w.advance),
            ("pawns.distantKing", w.distant_king),
            ("pawns.isolated", w.isolated),
            ("pawns.doubled", w.doubled),
            ("pawns.backward", w.backward),
            ("pawns.connected", w.connected),
            ("pawns.total", w.total),
            ("mobility.knights", m.knights),
            ("mobility.bishops", m.bishops),
            ("mobility.rooks", m.rooks),
            ("mobility.queens", m.queens),
            ("mobility.total", m.total),
            ("tactics.hanging", t.hanging),
            ("tactics.threats", t.threats),
            ("tactics.total", t.total),
            ("endgameScale", e.endgame_scale),
            ("total", e.total),
        ];
        println!(
            "rawTotal\t{}",
            fields
                .iter()
                .map(|(n, _)| *n)
                .collect::<Vec<_>>()
                .join("\t")
        );
        println!(
            "{}\t{}",
            e.raw_total,
            fields
                .iter()
                .map(|(_, v)| v.to_string())
                .collect::<Vec<_>>()
                .join("\t")
        );
    } else if args.first().map(String::as_str) == Some("--full-batch") {
        // One FEN per stdin line; one value row per FEN in --full column order.
        use std::io::BufRead;
        for line in std::io::stdin().lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            let fen = line.trim();
            if fen.is_empty() {
                continue;
            }
            let board: Board = fen.parse().map_err(|_| format!("invalid FEN {fen}"))?;
            let e = evaluate(&board);
            let (o, p, k, w, m, t) = (
                e.opening, e.position, e.king, e.pawns, e.mobility, e.tactics,
            );
            let values = [
                e.raw_total,
                e.foundation.material,
                o.center_occupation,
                o.development,
                o.bishop_freedom,
                o.queen_discipline,
                o.castling.live_readiness,
                o.castling.complete_history,
                o.castling.aborted_history,
                o.castling.historical_total,
                o.castling.total,
                0,
                o.coordination,
                o.total,
                p.piece_squares,
                p.activity,
                0,
                p.open_files,
                p.bishop_pair,
                p.rook_connection,
                p.outposts,
                p.total,
                k.castled,
                k.pawn_shield,
                k.safety,
                k.mop_up,
                k.total,
                w.passed,
                w.promotion_danger,
                w.stopper_quality,
                w.advance,
                w.distant_king,
                w.isolated,
                w.doubled,
                w.backward,
                w.connected,
                w.total,
                m.knights,
                m.bishops,
                m.rooks,
                m.queens,
                m.total,
                t.hanging,
                t.threats,
                t.total,
                e.endgame_scale,
                e.total,
            ];
            println!(
                "{}",
                values
                    .iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join("\t")
            );
        }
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
