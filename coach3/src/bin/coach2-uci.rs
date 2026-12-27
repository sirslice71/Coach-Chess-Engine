//! One owner of the UCI session. Only cancellation and ponder signals
//! cross the stdin boundary. All helpers are joined before changing state.
use coach_engine::coach2_search::uci::UciSession;
use std::{
    io::{self, BufRead, Write},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

type Signal = Arc<AtomicBool>;

struct Worker {
    stop: Signal,
    wake: Signal,
    pondering: bool,
    handle: JoinHandle<UciSession>,
}

fn emit(lines: Vec<String>) {
    let mut out = io::stdout().lock();
    for line in lines {
        if writeln!(out, "{line}").is_err() {
            break;
        }
    }
    let _ = out.flush();
}

impl Worker {
    fn start(mut session: UciSession, line: String) -> Self {
        let stop = Signal::default();
        let wake = Signal::default();
        let cancelled = stop.clone();
        let interrupt = wake.clone();
        let pondering = line.split_whitespace().any(|s| s == "ponder");
        let handle = thread::Builder::new()
            .name("coach-main".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let tokens: Vec<_> = line.split_whitespace().collect();
                let infinite = tokens.contains(&"infinite");
                let mut result = if infinite || pondering {
                    session.search_command("go depth 96", interrupt.clone())
                } else {
                    session.search_command(&line, cancelled.clone())
                };
                if infinite || pondering {
                    while !interrupt.load(Relaxed) {
                        thread::park_timeout(Duration::from_millis(10));
                    }
                    if pondering && !cancelled.load(Relaxed) {
                        // Preserve the warmed TT but allocate clock time only on hit.
                        let timed = tokens
                            .into_iter()
                            .filter(|&s| s != "ponder" && s != "infinite")
                            .collect::<Vec<_>>();
                        if timed.len() > 1 {
                            result = session.search_command(&timed.join(" "), cancelled);
                        }
                    }
                }
                emit(result);
                session
            })
            .expect("start main search");
        Self {
            stop,
            wake,
            pondering,
            handle,
        }
    }

    fn finish(self) -> UciSession {
        self.stop.store(true, Relaxed);
        self.wake.store(true, Relaxed);
        self.handle.thread().unpark();
        self.handle.join().expect("main search")
    }
}

fn main() {
    let mut session = Some(UciSession::default());
    let mut worker: Option<Worker> = None;
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Some(cmd) = line.split_whitespace().next() else {
            continue;
        };
        if let Some(active) = &worker {
            match cmd {
                "isready" => {
                    emit(vec!["readyok".into()]);
                    continue;
                }
                "ponderhit" => {
                    if active.pondering {
                        active.wake.store(true, Relaxed);
                        active.handle.thread().unpark();
                    }
                    continue;
                }
                "quit" | "stop" | "position" | "go" | "setoption" | "ucinewgame" | "uci"
                | "eval" => (),
                _ => continue,
            }
        }
        if let Some(active) = worker.take() {
            session = Some(active.finish());
        }
        match cmd {
            "quit" => return,
            "go" => worker = Some(Worker::start(session.take().unwrap(), line)),
            _ => emit(session.as_mut().unwrap().handle_line(&line)),
        }
    }
    if let Some(active) = worker {
        active.finish();
    }
}
