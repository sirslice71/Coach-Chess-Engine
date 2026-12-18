extern crate coach_engine;

use coach_engine::coach2_search::search::VirtualClock;
use coach_engine::coach2_search::uci::UciSession;
use coach_engine::coach2_search::DEFAULT_HASH_MB;
use std::io::{self, BufRead, Write};

fn main() {
    let mut current = String::new();
    let mut session = UciSession::new(DEFAULT_HASH_MB);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in io::stdin().lock().lines() {
        let line = line.expect("input");
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        assert_eq!(fields.len(), 3);
        if fields[0] != current {
            current = fields[0].to_owned();
            session = UciSession::new(DEFAULT_HASH_MB);
            session.handle_line("setoption name OpeningVariety value false");
            session.virtual_clock = Some(VirtualClock { base_ms: 0.0, ms_per_node: 0.1 });
        }
        let lines: Vec<_> = session.handle_line(fields[2]).into_iter().filter(|s| s != "option name ClockLeadExtension type check default false").collect();
        writeln!(out, "ROW {} {}", fields[1], lines.len()).expect("output");
        for response in lines {
            writeln!(out, "{response}").expect("output");
        }
    }
}
