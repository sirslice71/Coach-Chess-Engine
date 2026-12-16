use crate::{
    position::{move_text, parse_move, Position},
    search::{Limits, SearchInfo, Searcher, MATE, MATE_THRESHOLD},
    ENGINE_AUTHOR, ENGINE_NAME,
};
use cozy_chess::{Board, Color, Move};
use std::{
    io::{self, BufRead},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub type Output = Arc<dyn Fn(&str) + Send + Sync>;
struct Worker {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Searcher>,
}

pub struct Session {
    position: Position,
    position_usable: bool,
    searcher: Option<Searcher>,
    worker: Option<Worker>,
    output: Output,
    hash_mb: usize,
    overhead: u64,
}

impl Session {
    pub fn new(output: Output) -> Self {
        Self {
            position: Position::default(),
            position_usable: true,
            searcher: Some(Searcher::new(32)),
            worker: None,
            output,
            hash_mb: 32,
            overhead: 25,
        }
    }
    fn say(&self, text: &str) {
        (self.output)(text);
    }
    fn finish(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop.store(true, Ordering::Relaxed);
            match worker.handle.join() {
                Ok(searcher) => self.searcher = Some(searcher),
                Err(_) => {
                    self.say("info string search worker failed; hash reset");
                    self.searcher = Some(Searcher::new(self.hash_mb));
                }
            }
        }
    }

    pub fn command(&mut self, line: &str) -> bool {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(&command) = tokens.first() else {
            return true;
        };
        match command {
            "uci" => {
                self.say(&format!("id name {ENGINE_NAME}"));
                self.say(&format!("id author {ENGINE_AUTHOR}"));
                self.say("option name Hash type spin default 32 min 1 max 256");
                self.say("option name Threads type spin default 1 min 1 max 1");
                self.say("option name Move Overhead type spin default 25 min 0 max 1000");
                self.say("option name Clear Hash type button");
                self.say("uciok");
            }
            "isready" => self.say("readyok"),
            "ucinewgame" => {
                self.finish();
                self.position = Position::default();
                self.position_usable = true;
                if let Some(searcher) = &mut self.searcher {
                    searcher.clear();
                }
            }
            "setoption" => {
                if let Err(error) = self.set_option(&tokens) {
                    self.say(&format!("info string {error}"));
                }
            }
            "position" => {
                self.finish();
                match parse_position(&tokens[1..]) {
                    Ok(position) => {
                        self.position = position;
                        self.position_usable = true;
                    }
                    Err(error) => {
                        self.position_usable = false;
                        self.say(&format!("info string position rejected: {error}"));
                    }
                }
            }
            "go" => {
                self.finish();
                if !self.position_usable {
                    self.say("info string go rejected: no valid position; send position");
                    self.say("bestmove 0000");
                    return true;
                }
                match parse_go(&tokens[1..], self.position.board(), self.overhead) {
                    Ok(limits) => self.start(limits),
                    Err(error) => {
                        self.say(&format!("info string go rejected: {error}"));
                        self.say("bestmove 0000");
                    }
                }
            }
            "stop" => self.finish(),
            "quit" => {
                self.finish();
                return false;
            }
            "d" => {
                if self.position_usable {
                    self.say(&format!("info string fen {}", self.position.fen()));
                } else {
                    self.say("info string no valid position; send position");
                }
            }
            "debug" => {}
            _ => self.say(&format!("info string unknown command: {command}")),
        }
        true
    }

    fn set_option(&mut self, tokens: &[&str]) -> Result<(), String> {
        if tokens.get(1) != Some(&"name") {
            return Err("expected setoption name".into());
        }
        let value_index = tokens
            .iter()
            .position(|&t| t == "value")
            .unwrap_or(tokens.len());
        let name = tokens[2..value_index].join(" ").to_ascii_lowercase();
        let value = if value_index < tokens.len() {
            tokens[value_index + 1..].join(" ")
        } else {
            String::new()
        };
        match name.as_str() {
            "hash" => {
                let mb = value
                    .parse::<usize>()
                    .map_err(|_| "invalid Hash")?
                    .clamp(1, 256);
                self.finish();
                self.hash_mb = mb;
                self.searcher = Some(Searcher::new(mb));
            }
            "threads" => {
                if value != "1" {
                    return Err("only Threads=1 is supported in this foundation".into());
                }
            }
            "move overhead" | "moveoverhead" => {
                self.overhead = value
                    .parse::<u64>()
                    .map_err(|_| "invalid Move Overhead")?
                    .min(1000)
            }
            "clear hash" => {
                self.finish();
                self.searcher.as_mut().unwrap().clear();
            }
            _ => return Err(format!("unsupported option: {name}")),
        }
        Ok(())
    }

    fn start(&mut self, limits: Limits) {
        let mut searcher = self
            .searcher
            .take()
            .unwrap_or_else(|| Searcher::new(self.hash_mb));
        let position = self.position.clone();
        let root = position.board().clone();
        let output = self.output.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let spawned = thread::Builder::new()
            .name("coach-search".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                let wait_for_stop = limits.wait_for_stop;
                let result = searcher.search(&position, limits, worker_stop.clone(), |info| {
                    output(&info_line(&root, info))
                });
                while wait_for_stop && !worker_stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(1));
                }
                let text = result
                    .best_move
                    .map_or_else(|| "0000".into(), |mv| move_text(&root, mv));
                output(&format!("bestmove {text}"));
                searcher
            });
        match spawned {
            Ok(handle) => self.worker = Some(Worker { stop, handle }),
            Err(error) => {
                self.searcher = Some(Searcher::new(self.hash_mb));
                self.say(&format!("info string cannot start search: {error}"));
                self.say("bestmove 0000");
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.finish();
    }
}

pub fn run(input: impl BufRead, output: Output) -> io::Result<()> {
    let mut session = Session::new(output);
    for line in input.lines() {
        if !session.command(&line?) {
            break;
        }
    }
    Ok(())
}

pub fn parse_position(tokens: &[&str]) -> Result<Position, String> {
    let (mut position, mut at) = match tokens.first().copied() {
        Some("startpos") => (Position::default(), 1),
        Some("fen") if tokens.len() >= 7 => (Position::from_fen(&tokens[1..7].join(" "))?, 7),
        _ => return Err("expected startpos or a six-field FEN".into()),
    };
    if at < tokens.len() {
        if tokens[at] != "moves" {
            return Err("expected moves after position".into());
        }
        at += 1;
        for &text in &tokens[at..] {
            position.play_uci(text)?;
        }
    }
    Ok(position)
}

pub fn parse_go(tokens: &[&str], board: &Board, overhead: u64) -> Result<Limits, String> {
    let mut limits = Limits::default();
    let mut movetime = None;
    let mut wtime = None;
    let mut btime = None;
    let mut winc = 0;
    let mut binc = 0;
    let mut movestogo = 30;
    let mut infinite = false;
    let mut i = 0;
    while i < tokens.len() {
        let name = tokens[i];
        i += 1;
        if name == "infinite" {
            infinite = true;
            continue;
        }
        if name == "searchmoves" {
            let mut allowed = Vec::new();
            while i < tokens.len() && !is_go_keyword(tokens[i]) {
                if let Ok(mv) = parse_move(board, tokens[i]) {
                    if !allowed.contains(&mv) {
                        allowed.push(mv);
                    }
                }
                i += 1;
            }
            limits.root_moves = Some(allowed);
            continue;
        }
        if name == "ponder" || name == "mate" {
            return Err(format!("{name} is not implemented"));
        }
        if !matches!(
            name,
            "depth" | "nodes" | "movetime" | "wtime" | "btime" | "winc" | "binc" | "movestogo"
        ) {
            return Err(format!("unknown go argument: {name}"));
        }
        let value = tokens
            .get(i)
            .ok_or_else(|| format!("missing {name} value"))?
            .parse::<u64>()
            .map_err(|_| format!("invalid {name} value"))?;
        i += 1;
        match name {
            "depth" => limits.depth = value.clamp(1, 95) as u8,
            "nodes" => limits.nodes = Some(value),
            "movetime" => movetime = Some(value),
            "wtime" => wtime = Some(value),
            "btime" => btime = Some(value),
            "winc" => winc = value,
            "binc" => binc = value,
            "movestogo" => movestogo = value.clamp(1, 100),
            _ => unreachable!(),
        }
    }
    limits.wait_for_stop = infinite;
    if !infinite {
        if let Some(ms) = movetime {
            // Opt-in transport reserve; zero budget still returns a legal fallback.
            let ms = if cfg!(feature = "movetime-overhead") {
                ms.saturating_sub(overhead)
            } else {
                ms
            };
            limits.hard_time = Some(Duration::from_millis(ms));
        } else {
            let remaining = if board.side_to_move() == Color::White {
                wtime
            } else {
                btime
            };
            if let Some(remaining) = remaining {
                let increment = if board.side_to_move() == Color::White {
                    winc
                } else {
                    binc
                };
                let usable = remaining.saturating_sub(overhead).saturating_sub(10);
                let base = (usable / movestogo).saturating_add(increment.saturating_mul(3) / 4);
                let hard = base
                    .saturating_mul(3)
                    .min(usable / 5)
                    .max(1)
                    .min(usable.max(1));
                let soft = base.max(1).min(hard);
                limits.hard_time = Some(Duration::from_millis(hard));
                limits.soft_time = Some(Duration::from_millis(soft));
            }
        }
    }
    Ok(limits)
}

fn is_go_keyword(s: &str) -> bool {
    matches!(
        s,
        "depth"
            | "nodes"
            | "movetime"
            | "wtime"
            | "btime"
            | "winc"
            | "binc"
            | "movestogo"
            | "infinite"
            | "searchmoves"
            | "ponder"
            | "mate"
    )
}

pub fn info_line(root: &Board, info: &SearchInfo) -> String {
    let score = if info.score.abs() >= MATE_THRESHOLD {
        let moves = (MATE - info.score.abs() + 1) / 2;
        format!("mate {}", if info.score < 0 { -moves } else { moves })
    } else {
        format!("cp {}", info.score)
    };
    let mut board = root.clone();
    let mut pv = Vec::new();
    for &mv in &info.pv {
        if !board.is_legal(mv) {
            break;
        }
        pv.push(move_text(&board, mv));
        board.play_unchecked(mv);
    }
    let nps = (info.nodes as f64 / info.elapsed.as_secs_f64().max(0.000001)) as u64;
    format!(
        "info depth {} score {score} nodes {} time {} nps {nps} pv {}",
        info.depth,
        info.nodes,
        info.elapsed.as_millis(),
        pv.join(" ")
    )
}

pub fn legal_pv(root: &Board, moves: &[Move]) -> bool {
    let mut board = root.clone();
    for &mv in moves {
        if !board.is_legal(mv) {
            return false;
        }
        board.play_unchecked(mv);
    }
    true
}
