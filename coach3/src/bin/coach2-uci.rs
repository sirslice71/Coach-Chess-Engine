//! Opt-in UCI engine on the ported released Coach2 search (`coach2-search`
//! feature). Not the default Coach3 engine; see `coach2_search::uci`.

use std::io::{self, BufRead, Write};

use coach_engine::coach2_search::uci::UciSession;

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut session = UciSession::default();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let responses = session.handle_line(&line);
        let mut out = stdout.lock();
        for response in responses {
            if writeln!(out, "{response}").is_err() {
                return;
            }
        }
        if out.flush().is_err() || session.quit_requested {
            return;
        }
    }
}
