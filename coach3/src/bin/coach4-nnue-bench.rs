//! Coach 4.0 NNUE cost check (`coach4-nnue` feature).
//!
//! Times, per call, on positions from random games: the hand-written
//! evaluation, the net from scratch, the net's output from a kept
//! accumulator, and make+undo with and without accumulator updates.
//!
//! Usage: coach4-nnue-bench <net.bin> <fens.txt> [--rounds N]
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use coach_engine::coach2_eval;
use coach_engine::coach2_search::{JsMove, Pos};
use coach_engine::nnue::Network;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rounds: usize = args
        .iter()
        .position(|a| a == "--rounds")
        .and_then(|i| args.get(i + 1))
        .map_or(20, |v| v.parse().expect("number"));
    let net = Arc::new(Network::load(&args[0]).unwrap_or_else(|e| panic!("{}", e.0)));
    let fens = std::fs::read_to_string(&args[1]).expect("FEN file");

    // Random games from each FEN, kept as (start, moves).
    let mut rng = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut games: Vec<(String, Vec<JsMove>)> = Vec::new();
    let mut states = Vec::new();
    for fen in fens.lines().map(str::trim).filter(|l| !l.is_empty()) {
        for _ in 0..20 {
            let mut pos = Pos::from_fen(fen).expect("FEN");
            let mut line = Vec::new();
            for _ in 0..60 {
                let moves = pos.legal_moves();
                if moves.is_empty() {
                    break;
                }
                let mv = moves[(next() % moves.len() as u64) as usize];
                pos.make(&mv);
                line.push(mv);
                states.push((pos.state().board.clone(), pos.state().piece_squares));
            }
            games.push((fen.to_string(), line));
        }
    }
    let n = states.len() * rounds;
    let per = |t: Instant, calls: usize| t.elapsed().as_nanos() as f64 / calls as f64;

    let t = Instant::now();
    let mut sum = 0i64;
    for _ in 0..rounds {
        for (board, ps) in &states {
            sum += i64::from(coach2_eval::evaluate_with_piece_squares(black_box(board), *ps).total);
        }
    }
    let hand = per(t, n);
    black_box(sum);

    let mut acc = vec![0i16; 2 * net.hidden()];
    let t = Instant::now();
    for _ in 0..rounds {
        for (board, _) in &states {
            net.refresh(black_box(board), &mut acc);
            sum += i64::from(net.evaluate(&acc, board.side_to_move()));
        }
    }
    let scratch = per(t, n);

    let accs: Vec<(Vec<i16>, cozy_chess::Color)> = states
        .iter()
        .map(|(b, _)| {
            let mut a = vec![0i16; 2 * net.hidden()];
            net.refresh(b, &mut a);
            (a, b.side_to_move())
        })
        .collect();
    let t = Instant::now();
    for _ in 0..rounds {
        for (a, stm) in &accs {
            sum += i64::from(net.evaluate(black_box(a), *stm));
        }
    }
    let output = per(t, n);
    black_box(sum);

    let mut make_cost = [0.0f64; 2];
    for (slot, with_net) in [(0, false), (1, true)] {
        let mut calls = 0;
        let t = Instant::now();
        for _ in 0..rounds {
            for (fen, line) in &games {
                let mut pos = Pos::from_fen(fen).expect("FEN");
                if with_net {
                    pos.set_network(Some(Arc::clone(&net)));
                }
                for mv in line {
                    pos.make(black_box(mv));
                }
                for _ in line {
                    pos.undo();
                }
                calls += line.len();
            }
        }
        make_cost[slot] = per(t, calls);
    }

    // The accumulator update alone: one quiet move's pair, pushed and popped.
    let mut stack = coach_engine::nnue::NnueStack::new(Arc::clone(&net));
    stack.push_refresh(&states[0].0);
    let quiet = [(cozy_chess::Color::White, cozy_chess::Piece::Knight, 6usize)];
    let to = [(cozy_chess::Color::White, cozy_chess::Piece::Knight, 21usize)];
    let calls = 2_000_000;
    let t = Instant::now();
    for _ in 0..calls {
        stack.push_update(black_box(&quiet), black_box(&to));
        stack.materialize();
        black_box(stack.top());
        stack.pop();
    }
    let update = per(t, calls);

    println!("positions         {}", states.len());
    println!("net               (768 -> {})x2 -> 1", net.hidden());
    println!("hand-written eval {hand:8.1} ns per call");
    println!("net from scratch  {scratch:8.1} ns per call");
    println!("net output only   {output:8.1} ns per call (accumulator kept)");
    println!("update alone      {update:8.1} ns per quiet move");
    println!("make+undo plain   {:8.1} ns per move", make_cost[0]);
    println!("make+undo + net   {:8.1} ns per move", make_cost[1]);
}
