//! Identical public-API driver for the frozen base and all implementation builds.
use coach_engine::coach2_search::search::VirtualClock;
use coach_engine::coach2_search::uci::UciSession;
use coach_engine::coach2_search::{Pos, DEFAULT_HASH_MB};
use coach_engine::nnue::Network;
use std::io::{self, BufRead, Write};
use std::sync::Arc;

fn main() {
    let path = std::env::var("COACH4_NET").unwrap_or_default();
    if std::env::args().any(|a| a == "--evals") {
        let net = Arc::new(Network::load(&path).unwrap());
        #[cfg(feature = "implementation")]
        eprintln!(
            "IMPLEMENTATION backend={} lazy={}",
            net.backend(),
            std::env::var("COACH4_LAZY").as_deref() == Ok("true")
        );
        #[cfg(not(feature = "implementation"))]
        eprintln!("IMPLEMENTATION backend=base lazy=false");
        let mut out = io::BufWriter::new(io::stdout().lock());
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 3);
            let mut pos = if fields[1] == "startpos" {
                Pos::startpos()
            } else {
                Pos::from_fen(fields[1]).unwrap()
            };
            pos.set_network(Some(Arc::clone(&net)));
            #[cfg(feature = "implementation")]
            pos.set_nnue_lazy(std::env::var("COACH4_LAZY").as_deref() == Ok("true"));
            for mv in fields[2].split_whitespace() {
                pos.apply_uci(mv).unwrap();
            }
            let score = pos.nnue_eval().unwrap();
            let scratch = net.evaluate_board(pos.board());
            assert_eq!(score, scratch);
            write!(out, "{}\t{score}\t{scratch}", fields[0]).unwrap();
            for x in pos.nnue().unwrap().top() {
                write!(out, "\t{x}").unwrap();
            }
            writeln!(out).unwrap();
        }
        return;
    }
    let mut current = String::new();
    let mut session = UciSession::new(DEFAULT_HASH_MB);
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        assert_eq!(fields.len(), 3);
        if current != fields[0] {
            current = fields[0].to_owned();
            session = UciSession::new(DEFAULT_HASH_MB);
            session.handle_line("setoption name OpeningVariety value false");
            #[cfg(feature = "implementation")]
            session.handle_line(&format!(
                "setoption name NNUELazy value {}",
                std::env::var("COACH4_LAZY").as_deref() == Ok("true")
            ));
            if !path.is_empty() {
                session.handle_line(&format!("setoption name EvalFile value {path}"));
            }
            session.virtual_clock = Some(VirtualClock {
                base_ms: 0.0,
                ms_per_node: 0.1,
            });
        }
        let lines: Vec<_> = session
            .handle_line(fields[2])
            .into_iter()
            .filter(|l| l != "option name NNUELazy type check default false")
            .collect();
        writeln!(out, "ROW {} {}", fields[1], lines.len()).unwrap();
        for response in lines {
            writeln!(out, "{response}").unwrap();
        }
    }
}
