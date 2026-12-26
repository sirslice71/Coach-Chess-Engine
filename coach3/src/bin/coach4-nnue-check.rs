//! Coach 4.0 NNUE self-check (`coach4-nnue` feature).
//!
//! Loads a bullet `quantised.bin`, then from each FEN in a file plays random
//! legal moves through Coach's own make/undo (incremental accumulators),
//! checking at every position that the kept accumulators equal a fresh
//! computation. Prints one line per sampled position:
//! `<incremental score>\t<scratch score>\t<FEN>` (side to move, centipawns),
//! for comparison with bullet's reference (`coach4-bullet-check`) or float
//! evaluation (`coach4-trainer eval`).
//!
//! Usage: coach4-nnue-check <net.bin> <fens.txt> [--plies N] [--walks N] [--seed N]
use std::sync::Arc;

use coach_engine::coach2_search::Pos;
use coach_engine::nnue::Network;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str, default: u64| -> u64 {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map_or(default, |v| v.parse().expect("number"))
    };
    let net = Arc::new(Network::load(&args[0]).unwrap_or_else(|e| panic!("{}", e.0)));
    let fens = std::fs::read_to_string(&args[1]).expect("FEN file");
    let plies = flag("--plies", 40);
    let walks = flag("--walks", 1);
    let mut rng = flag("--seed", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let (mut checked, mut printed) = (0u64, 0u64);
    for fen in fens.lines().map(str::trim) {
        if fen.is_empty() || fen.starts_with('#') {
            continue;
        }
        for _ in 0..walks {
            let mut pos = Pos::from_fen(fen).expect("FEN");
            pos.set_network(Some(Arc::clone(&net)));
            pos.set_nnue_lazy(args.iter().any(|a| a == "--lazy"));
            let mut line = 0;
            loop {
                let incremental = pos.nnue_eval().expect("net attached");
                let scratch = net.evaluate_board(pos.board());
                let kept = pos.nnue().expect("net").top().to_vec();
                let mut fresh = vec![0i16; kept.len()];
                net.refresh(pos.board(), &mut fresh);
                assert_eq!(kept, fresh, "accumulator drift at {}", pos.board());
                checked += 1;
                // Print the start, every 5th ply and the end of each walk.
                let moves = pos.legal_moves();
                if line % 5 == 0 || moves.is_empty() || line == plies {
                    println!("{incremental}\t{scratch}\t{}", pos.board());
                    printed += 1;
                }
                if moves.is_empty() || line == plies {
                    break;
                }
                // Prefer captures, promotions, castling and en passant half
                // the time, so the special updates are exercised often.
                let special: Vec<_> = moves
                    .iter()
                    .filter(|m| m.is_capture() || m.is_promotion() || m.is_castle())
                    .collect();
                let mv = if !special.is_empty() && next() % 2 == 0 {
                    *special[(next() % special.len() as u64) as usize]
                } else {
                    moves[(next() % moves.len() as u64) as usize]
                };
                pos.make(&mv);
                line += 1;
            }
            // Walk back to the start: undo must restore every pair.
            while pos.moves_made() > 0 {
                pos.undo();
            }
            let mut fresh = vec![0i16; 2 * net.hidden()];
            net.refresh(pos.board(), &mut fresh);
            assert_eq!(pos.nnue().expect("net").top(), &fresh[..], "undo drift");
        }
    }
    eprintln!("checked {checked} positions incrementally, printed {printed}");
}
