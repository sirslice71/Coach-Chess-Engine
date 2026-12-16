//! Fixed-depth probe for the isolated Coach2 search port.
//!
//! Reads tab-separated jobs on stdin: `id<TAB>fen|startpos<TAB>uci moves<TAB>depth`
//! and prints one JSON object per job with the released search's observables.
use coach_engine::coach2_search::{Options, Pos, Search, DEFAULT_HASH_MB};
use std::io::{self, BufRead, Write};

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        let line = line.strip_suffix('\r').unwrap_or(&line);
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            eprintln!("expected 4 tab-separated fields: {line}");
            std::process::exit(2);
        }
        if !fields[0]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        {
            eprintln!(
                "job ids may only use letters, digits, '_', '.' and '-': {}",
                fields[0]
            );
            std::process::exit(2);
        }
        let mut pos = if fields[1] == "startpos" {
            Pos::startpos()
        } else {
            Pos::from_fen(fields[1]).unwrap_or_else(|e| panic!("{}: {e:?}", fields[0]))
        };
        for mv in fields[2].split_whitespace() {
            pos.apply_uci(mv)
                .unwrap_or_else(|e| panic!("{}: {e:?}", fields[0]));
        }
        let depth: i32 = fields[3].parse().expect("depth");
        let mut search = Search::new(pos, DEFAULT_HASH_MB);
        let r = search.best_move(depth, &Options::default());
        let s = r.stats;
        let pv: Vec<String> = r.pv.iter().map(|m| format!("\"{}\"", m.uci())).collect();
        let root: Vec<String> = r
            .root_moves
            .iter()
            .map(|m| {
                let bound = m
                    .bound
                    .map_or("null".to_string(), |b| format!("\"{}\"", b.name()));
                format!("[\"{}\",{},{}]", m.mv.uci(), m.score, bound)
            })
            .collect();
        let best = r
            .best
            .map_or("null".to_string(), |m| format!("\"{}\"", m.uci()));
        writeln!(
            out,
            "{{\"id\":\"{}\",\"best\":{},\"score\":{},\"depth\":{},\"nodes\":{},\"leafNodes\":{},\"cutoffs\":{},\"pv\":[{}],\"root\":[{}],\"stop\":\"{}\",\"stats\":{{\"nullCutoffs\":{},\"lmr\":{},\"see\":{},\"lmp\":{},\"rfp\":{},\"se\":{},\"qtt\":{},\"asp\":{}}}}}",
            fields[0], best, r.score, r.completed_depth, s.nodes, s.leaf_nodes, s.cutoffs,
            pv.join(","), root.join(","), r.stop_reason, s.null_cutoffs, s.lmr_reductions,
            s.see_prunes, s.late_move_prunes, s.reverse_futility_cutoffs, s.singular_tests,
            s.qtt_hits, s.aspiration_researches
        )
        .expect("stdout");
    }
}
