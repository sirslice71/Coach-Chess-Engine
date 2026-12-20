//! One persistent Stockfish child per worker; never used as a clocked player.
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use super::{error, Result};

#[derive(Clone, Debug)]
pub struct Label {
    pub wdl_stm: Option<[u16; 3]>,
    pub cp_stm: Option<i32>,
    pub mate_stm: Option<i32>,
    pub nodes: u64,
}

pub struct Teacher {
    child: Child,
    input: ChildStdin,
    output: Receiver<std::io::Result<String>>,
    pub name: String,
}

pub(super) fn isolate(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Isolate teacher processes from console Ctrl+C/Break so draining can finish.
        command.creation_flags(0x0000_0200 | 0x0800_0000);
    }
}

pub(super) fn is_stockfish19(name: &str) -> bool {
    name == "Stockfish 19" || name.starts_with("Stockfish 19 ")
}

impl Teacher {
    pub fn new(path: &Path, hash: usize) -> Result<Self> {
        let mut command = Command::new(path);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        isolate(&mut command);
        let mut child = command.spawn()?;
        let input = child.stdin.take().ok_or_else(|| error("Stockfish stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| error("Stockfish stdout"))?;
        let (sender, output) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            child,
            input,
            output,
            name: String::new(),
        };
        this.send("uci")?;
        let lines = this.until("uciok")?;
        this.name = lines
            .iter()
            .find_map(|l| l.strip_prefix("id name "))
            .unwrap_or("")
            .to_string();
        if !is_stockfish19(&this.name) {
            return Err(error(format!(
                "Teacher must report id name Stockfish 19; got {:?}",
                this.name
            )));
        }
        for option in ["Threads", "Hash", "UCI_ShowWDL"] {
            if !lines
                .iter()
                .any(|l| l.starts_with(&format!("option name {option} ")))
            {
                return Err(error(format!("Teacher missing {option} option")));
            }
        }
        this.send("setoption name Threads value 1")?;
        this.send(&format!("setoption name Hash value {hash}"))?;
        this.send("setoption name UCI_ShowWDL value true")?;
        this.send("isready")?;
        this.until("readyok")?;
        Ok(this)
    }

    fn send(&mut self, command: &str) -> Result<()> {
        writeln!(self.input, "{command}")?;
        self.input.flush()?;
        Ok(())
    }

    fn until(&mut self, end: &str) -> Result<Vec<String>> {
        let mut lines = Vec::new();
        loop {
            let line = self
                .output
                .recv_timeout(Duration::from_secs(120))
                .map_err(|_| error("Stockfish EOF/120s response timeout"))??;
            let done = line == end || (end == "bestmove" && line.starts_with("bestmove "));
            lines.push(line);
            if done {
                return Ok(lines);
            }
        }
    }

    pub fn label(&mut self, fen: &str, nodes: u64) -> Result<Label> {
        self.send("ucinewgame")?;
        self.send("setoption name Clear Hash")?;
        self.send("isready")?;
        self.until("readyok")?;
        self.send(&format!("position fen {fen}"))?;
        self.send(&format!("go nodes {nodes}"))?;
        let lines = self.until("bestmove")?;
        parse_label(&lines)
    }
}

pub fn parse_label(lines: &[String]) -> Result<Label> {
    let mut cp = None;
    let mut mate = None;
    let mut nodes = 0;
    let mut found = false;
    let mut wdl = None;
    for line in lines {
        if !line.starts_with("info ") {
            continue;
        }
        let words: Vec<_> = line.split_whitespace().collect();
        if let Some(i) = words.iter().position(|&w| w == "nodes") {
            nodes = words
                .get(i + 1)
                .and_then(|w| w.parse().ok())
                .unwrap_or(nodes);
        }
        if words.contains(&"lowerbound") || words.contains(&"upperbound") {
            continue;
        }
        if let Some(i) = words.iter().position(|&w| w == "score") {
            wdl = None;
            match words.get(i + 1) {
                Some(&"cp") => {
                    mate = None;
                    cp = Some(
                        words
                            .get(i + 2)
                            .ok_or_else(|| error("Missing teacher score"))?
                            .parse()?,
                    );
                    let index = words
                        .iter()
                        .position(|&w| w == "wdl")
                        .ok_or_else(|| error("Stockfish exact cp row missing WDL"))?;
                    let values: Vec<u16> = words
                        .iter()
                        .skip(index + 1)
                        .take(3)
                        .map(|v| v.parse())
                        .collect::<std::result::Result<_, _>>()?;
                    if values.len() != 3
                        || values.iter().map(|v| u32::from(*v)).sum::<u32>() != 1000
                    {
                        return Err(error("Invalid Stockfish WDL (must sum to 1000)"));
                    }
                    wdl = Some([values[0], values[1], values[2]]);
                    found = true;
                }
                Some(&"mate") => {
                    mate = Some(
                        words
                            .get(i + 2)
                            .ok_or_else(|| error("Missing teacher mate distance"))?
                            .parse()?,
                    );
                    cp = None;
                    found = true;
                }
                _ => {}
            }
        }
    }
    if !found {
        return Err(error("Teacher returned no exact cp/mate score"));
    }
    Ok(Label {
        wdl_stm: wdl,
        cp_stm: cp,
        mate_stm: mate,
        nodes,
    })
}

impl Drop for Teacher {
    fn drop(&mut self) {
        let _ = self.send("quit");
        // Kill/reap even after timeout or a broken UCI pipe: no orphan engines.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
