//! Coach 4.0 clock-lead parity driver: replays UCI commands through
//! `UciSession` on a virtual clock (0.1 ms per node), so timed searches are
//! deterministic. Input lines: `session<TAB>id<TAB>command`. A new session
//! starts fresh and, before its first command, gets each line of the
//! COACH4_SETUP environment variable (separated by `|`).
use coach_engine::coach2_search::search::VirtualClock;
use coach_engine::coach2_search::uci::UciSession;
use coach_engine::coach2_search::DEFAULT_HASH_MB;
use std::io::{self, BufRead, Write};

fn main() {
    let setup = std::env::var("COACH4_SETUP").unwrap_or_default();
    let mut current = String::new();
    let mut session = UciSession::new(DEFAULT_HASH_MB);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in io::stdin().lock().lines() {
        let line = line.expect("input");
        let fields: Vec<_> = line.splitn(3, '\t').collect();
        assert_eq!(fields.len(), 3, "{line}");
        if fields[0] != current {
            current = fields[0].to_owned();
            session = UciSession::new(DEFAULT_HASH_MB);
            session.handle_line("setoption name OpeningVariety value false");
            for cmd in setup.split('|').filter(|c| !c.trim().is_empty()) {
                for r in session.handle_line(cmd.trim()) {
                    writeln!(out, "SETUP {r}").expect("output");
                }
            }
            session.virtual_clock = Some(VirtualClock {
                base_ms: 0.0,
                ms_per_node: 0.1,
            });
        }
        let lines: Vec<_> = session
            .handle_line(fields[2])
            .into_iter()
            // Only the eight new option advertisements differ; existing lines stay exact.
            .filter(|s| {
                ![
                    "option name ImprovingLMR ",
                    "option name ImprovingLMRBoth ",
                    "option name ImprovingMargins ",
                    "option name IIR ",
                    "option name ProbCut ",
                    "option name MultiCut ",
                    "option name PVReductionGuard ",
                    "option name QuietPruningGuard ",
                ]
                .iter()
                .any(|prefix| s.starts_with(prefix))
            })
            .collect();
        writeln!(out, "ROW {} {}", fields[1], lines.len()).expect("output");
        for response in lines {
            writeln!(out, "{response}").expect("output");
        }
    }
}
