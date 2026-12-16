use crate::{
    position::{move_text, perft, Position},
    search::{Limits, Searcher},
};
use std::{
    hint::black_box,
    io::{self, Write},
    sync::{atomic::AtomicBool, Arc},
    time::Instant,
};

pub const CORPUS: [(&str, &str, u8, u64); 6] = [
    (
        "startpos",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        5,
        4_865_609,
    ),
    (
        "kiwipete",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        4,
        4_085_603,
    ),
    (
        "rook-ending",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        5,
        674_624,
    ),
    (
        "promotions",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        4,
        422_333,
    ),
    (
        "underpromotions",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        4,
        2_103_487,
    ),
    (
        "middlegame",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        4,
        3_894_594,
    ),
];

pub fn run(depth: u8, mut out: impl Write) -> Result<(), String> {
    if depth == 0 || depth > 10 {
        return Err("benchmark depth must be 1..10".into());
    }
    writeln!(out, "kind\tid\tdepth\tnodes\tms\tnps\tbestmove\tscore").map_err(io_error)?;
    for &(id, fen, perft_depth, expected) in &CORPUS {
        let position = Position::from_fen(fen)?;
        let started = Instant::now();
        let nodes = black_box(perft(position.board(), perft_depth));
        let elapsed = started.elapsed();
        if nodes != expected {
            return Err(format!("perft {id}: expected {expected}, got {nodes}"));
        }
        writeln!(
            out,
            "perft\t{id}\t{perft_depth}\t{nodes}\t{:.3}\t{}\t-\t-",
            elapsed.as_secs_f64() * 1000.0,
            (nodes as f64 / elapsed.as_secs_f64().max(0.000001)) as u64
        )
        .map_err(io_error)?;
        let result = Searcher::new(32).search(
            &position,
            Limits {
                depth,
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let mv = result
            .best_move
            .map_or_else(|| "0000".into(), |mv| move_text(position.board(), mv));
        let nps = (result.nodes as f64 / result.elapsed.as_secs_f64().max(0.000001)) as u64;
        writeln!(
            out,
            "search\t{id}\t{}\t{}\t{:.3}\t{nps}\t{mv}\t{}",
            result.depth,
            result.nodes,
            result.elapsed.as_secs_f64() * 1000.0,
            result.score
        )
        .map_err(io_error)?;
    }
    Ok(())
}
fn io_error(e: io::Error) -> String {
    e.to_string()
}

pub fn run_suite(depth: u8, profile: bool, out: impl Write) -> Result<(), String> {
    let cases: Vec<_> = crate::fixtures::suite().collect();
    run_cases(depth, profile, &cases, out)
}

pub fn run_king_suite(depth: u8, profile: bool, out: impl Write) -> Result<(), String> {
    let cases: Vec<_> = crate::fixtures::KING_ORDER.iter().collect();
    run_cases(depth, profile, &cases, out)
}

fn run_cases(
    depth: u8,
    profile: bool,
    cases: &[&crate::fixtures::Fixture<'_>],
    mut out: impl Write,
) -> Result<(), String> {
    if depth == 0 || depth > 6 {
        return Err("suite depth must be 1..6".into());
    }
    if profile && !cfg!(feature = "profile") {
        return Err("rebuild with --features profile for counters/timers".into());
    }
    writeln!(out, "id\tdepth\tnodes\tscore\tbestmove\tpv\tgen_calls\teval_calls\torder_calls\torder_keys\tgenerated_moves\tqnodes\ttt_hits\ttt_cutoffs\tgen_ns\teval_ns\torder_ns\telapsed_ms\tpvs_scouts\tpvs_researches\tpvs_root_scouts\tpvs_root_researches\tquiet_history_rewards\tquiet_history_penalties\tlazy_ordering_nodes\tlazy_ordering_picks\tlazy_ordering_comparisons\tlazy_unselected_moves\tbuffered_moves\tq_legal_probes\tttp_probes\tttp_empty\tttp_collisions\tttp_root_hits\tttp_depth_rejected\tttp_exact_cutoffs\tttp_lower_cutoffs\tttp_upper_cutoffs\tttp_bound_rejected\tttp_stores\tttp_empty_stores\tttp_same_key_stores\tttp_collision_stores\tq_filter_checks\tq_filter_batches\teval_computations\teval_cache_hits\teval_cache_misses\teval_cache_bytes\tq_source_masks\tq_source_attack_calls\tq_source_candidates\tq_source_empty\tasp_direct_requests\tasp_direct_interruptions\tasp_narrow_attempts\tasp_narrow_interruptions\tasp_window_successes\tasp_fail_lows\tasp_fail_highs\tasp_full_researches\tasp_research_interruptions\tasp_reported_iterations\tscratch_sorts\tscratch_small_sorts\tscratch_large_sorts\tscratch_moves\tscratch_small_moves\tscratch_large_moves\tscratch_logical_scratch_slots\tq_pawn_maps\tq_pawn_origins\ttt_entries\ttt_entry_bytes\ttt_reference_entry_bytes\ttt_table_bytes\tttord_main_sorts\tttord_main_moves\tttord_tt_first_eligible\tttord_tt_first_cutoffs\tttord_tt_first_tail_keys\tttord_root_eligible\tttord_root_cutoffs\tttord_root_tail_keys\tttord_null_eligible\tttord_null_cutoffs").map_err(io_error)?;
    for fixture in cases {
        let position = fixture.position()?;
        let mut searcher = Searcher::new(32);
        let result = searcher.search(
            &position,
            Limits {
                depth,
                ..Limits::default()
            },
            Arc::new(AtomicBool::new(false)),
            |_| {},
        );
        let mut board = position.board().clone();
        let mut pv = Vec::new();
        for &mv in &result.pv {
            if !board.is_legal(mv) {
                return Err(format!("illegal PV in {}", fixture.id));
            }
            pv.push(move_text(&board, mv));
            board.play_unchecked(mv);
        }
        let best = result
            .best_move
            .map_or_else(|| "0000".into(), |mv| move_text(position.board(), mv));
        let p = searcher.profile();
        let q = searcher.quiescence_profile();
        let tt = searcher.tt_profile();
        let e = searcher.evaluation_profile();
        let a = searcher.aspiration_profile();
        let scratch = searcher.ordering_scratch_profile();
        let table = searcher.tt_table_info();
        let opportunity = searcher.ordering_opportunity_profile();
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            fixture.id,
            result.depth,
            result.nodes,
            result.score,
            best,
            pv.join(" "),
            p.generation_calls,
            p.evaluation_calls,
            p.ordering_calls,
            p.ordering_keys,
            p.generated_moves,
            p.quiescence_nodes,
            p.tt_hits,
            p.tt_cutoffs,
            p.generation_ns,
            p.evaluation_ns,
            p.ordering_ns,
            result.elapsed.as_secs_f64() * 1000.0,
            p.pvs_scouts,
            p.pvs_researches,
            p.pvs_root_scouts,
            p.pvs_root_researches,
            p.quiet_history_rewards,
            p.quiet_history_penalties,
            p.lazy_ordering_nodes,
            p.lazy_ordering_picks,
            p.lazy_ordering_comparisons,
            p.lazy_unselected_moves,
            q.buffered_moves,
            q.q_legal_probes,
            tt.probes,
            tt.empty,
            tt.collisions,
            tt.root_hits,
            tt.depth_rejected,
            tt.exact_cutoffs,
            tt.lower_cutoffs,
            tt.upper_cutoffs,
            tt.bound_rejected,
            tt.stores,
            tt.empty_stores,
            tt.same_key_stores,
            tt.collision_stores,
            q.q_filter_checks,
            q.q_filter_batches,
            e.computations,
            e.cache_hits,
            e.cache_misses,
            searcher.evaluation_cache_bytes(),
            q.q_source_masks,
            q.q_source_attack_calls,
            q.q_source_candidates,
            q.q_source_empty,
            a.direct_requests,
            a.direct_interruptions,
            a.narrow_attempts,
            a.narrow_interruptions,
            a.window_successes,
            a.fail_lows,
            a.fail_highs,
            a.full_researches,
            a.research_interruptions,
            a.reported_iterations,
            scratch.sorts,
            scratch.small_sorts,
            scratch.large_sorts,
            scratch.moves,
            scratch.small_moves,
            scratch.large_moves,
            scratch.logical_scratch_slots,
            q.q_pawn_maps,
            q.q_pawn_origins,
            table.entries,
            table.entry_bytes,
            table.reference_entry_bytes,
            table.table_bytes,
            opportunity.main_sorts,
            opportunity.main_moves,
            opportunity.tt_first_eligible,
            opportunity.tt_first_cutoffs,
            opportunity.tt_first_tail_keys,
            opportunity.root_eligible,
            opportunity.root_cutoffs,
            opportunity.root_tail_keys,
            opportunity.null_eligible,
            opportunity.null_cutoffs
        )
        .map_err(io_error)?;
    }
    Ok(())
}
