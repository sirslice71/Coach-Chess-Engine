//! Shared PGN journal: complete-game append buffers, prefix-safe crash recovery, global rounds.
use super::{
    error,
    store::{atomic_json, Finished, Manifest},
    uci, Config, Result,
};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Annotation {
    pub sf: String,
    pub coach: String,
}
pub(super) fn cp(value: i32) -> String {
    if value.abs() >= 90000 {
        let moves = (100000 - value.abs() + 1) / 2;
        if moves == 0 && value < 0 {
            "#-0".into()
        } else {
            format!("#{}", if value < 0 { -moves } else { moves })
        }
    } else {
        format!("{:+.2}", f64::from(value) / 100.0)
    }
}
pub(super) fn sf_score(value: &uci::Label, white: bool) -> String {
    if let Some(cp_stm) = value.cp_stm {
        cp(if white { cp_stm } else { -cp_stm })
    } else {
        format!(
            "#{}",
            value.mate_stm.unwrap_or(0) * if white { 1 } else { -1 }
        )
    }
}
struct Formatter {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl Formatter {
    fn new() -> Result<Self> {
        let mut cmd = Command::new("python");
        cmd.args(["-u", "-X", "utf8", "coach4/datagen/pgn_format.py"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        uci::isolate(&mut cmd);
        let mut child = cmd.spawn()?;
        Ok(Self {
            input: child
                .stdin
                .take()
                .ok_or_else(|| error("PGN formatter stdin"))?,
            output: BufReader::new(
                child
                    .stdout
                    .take()
                    .ok_or_else(|| error("PGN formatter stdout"))?,
            ),
            child,
        })
    }
    fn call(&mut self, value: &Value) -> Result<Value> {
        serde_json::to_writer(&mut self.input, value)?;
        self.input.write_all(b"\n")?;
        self.input.flush()?;
        let mut line = String::new();
        if self.output.read_line(&mut line)? == 0 {
            return Err(error("PGN formatter stopped"));
        }
        let value: Value = serde_json::from_str(&line)?;
        if value["ok"] != true {
            return Err(error(format!("PGN formatter: {}", value["error"])));
        }
        Ok(value)
    }
}
impl Drop for Formatter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn suffix(path: &Path, name: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(name);
    s.into()
}
#[derive(Serialize, Deserialize)]
struct Journal {
    before: u64,
    round: u64,
    payload: String,
}
fn recover(file: &mut File, journal_path: &Path, state_path: &Path) -> Result<()> {
    if !journal_path.is_file() {
        return Ok(());
    }
    let journal: Journal = serde_json::from_reader(File::open(journal_path)?)?;
    let len = file.metadata()?.len();
    let end = journal.before + journal.payload.len() as u64;
    if len < journal.before || len > end {
        return Err(error(
            "PGN changed outside its journal; refusing to truncate committed data",
        ));
    }
    file.seek(SeekFrom::Start(journal.before))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    if !journal.payload.as_bytes().starts_with(&tail) {
        return Err(error(
            "PGN tail differs from pending journal; manual inspection required",
        ));
    }
    if len != end {
        file.set_len(journal.before)?;
        file.seek(SeekFrom::End(0))?;
        file.write_all(journal.payload.as_bytes())?;
        file.sync_all()?;
    }
    atomic_json(state_path, &json!({"length":end,"round":journal.round}))?;
    fs::remove_file(journal_path)?;
    Ok(())
}
pub(super) struct Writer {
    file: File,
    _lock: File,
    formatter: Formatter,
    path: PathBuf,
    journal: PathBuf,
    state: PathBuf,
    seen: HashSet<String>,
    length: u64,
    pub round: u64,
    pub appended: u64,
}
impl Writer {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(suffix(path, ".lock"))?;
        lock.try_lock_exclusive()
            .map_err(|_| error("Shared PGN is locked by another datagen run"))?;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .append(true)
            .open(path)?;
        let journal = suffix(path, ".pending.json");
        let state = suffix(path, ".state.json");
        recover(&mut file, &journal, &state)?;
        let mut formatter = Formatter::new()?;
        // Always index the actual file, not just a cached counter.
        let scanned = formatter.call(&json!({"op":"scan","path":path}))?;
        let round = scanned["round"]
            .as_u64()
            .ok_or_else(|| error("Invalid PGN round index"))?;
        let seen: HashSet<String> = serde_json::from_value(scanned["keys"].clone())?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::End(0))?;
        atomic_json(&state, &json!({"length":length,"round":round}))?;
        Ok(Self {
            file,
            _lock: lock,
            formatter,
            path: path.into(),
            journal,
            state,
            seen,
            length,
            round,
            appended: 0,
        })
    }
    pub fn append(&mut self, c: &Config, manifest: &Manifest, game: &Finished) -> Result<()> {
        let key = format!("{}:{}", manifest.dataset_id, game.id);
        if self.seen.contains(&key) {
            return Ok(());
        }
        if self.file.metadata()?.len() != self.length {
            return Err(error("PGN was modified by another writer"));
        }
        let headers = json!({"Event":"Coach selfplay","Round":(self.round+1).to_string(),
            "White":"Coach 4.0","Black":"Coach 4.0","NetSHA256":manifest.net_sha256,
            "Stockfish":manifest.stockfish_name,"StockfishSHA256":manifest.stockfish_sha256,
            "Nodes":c.nodes.to_string(),"SFNodes":c.sf_nodes.to_string(),
            "Result":match game.game.result{Some(2)=>"1-0",Some(0)=>"0-1",Some(1)=>"1/2-1/2",_=>"*"},
            "Termination":game.game.reason,"DatasetId":manifest.dataset_id,"GameId":game.id.to_string()});
        let rendered = self.formatter.call(&json!({"op":"game","headers":headers,
            "moves":game.game.moves,"annotations":game.annotations}))?;
        let mut payload = rendered["text"]
            .as_str()
            .ok_or_else(|| error("Missing PGN text"))?
            .to_string();
        if self.length > 0 {
            self.file.seek(SeekFrom::End(-1))?;
            let mut last = [0];
            self.file.read_exact(&mut last)?;
            if last[0] != b'\n' {
                payload = "\n\n".to_string() + &payload;
            }
        }
        let journal = Journal {
            before: self.length,
            round: self.round + 1,
            payload,
        };
        atomic_json(&self.journal, &journal)?;
        self.file.seek(SeekFrom::End(0))?;
        // One complete, rendered game buffer; journal recovers a partial filesystem write.
        self.file.write_all(journal.payload.as_bytes())?;
        self.file.sync_all()?;
        self.length += journal.payload.len() as u64;
        self.round += 1;
        atomic_json(
            &self.state,
            &json!({"length":self.length,"round":self.round}),
        )?;
        fs::remove_file(&self.journal)?;
        self.seen.insert(key);
        self.appended += 1;
        Ok(())
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovers_partial_game_once_without_changing_committed_prefix() {
        let dir = std::env::temp_dir().join(format!(
            "coach-pgn-recover-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("games.pgn");
        let journal = suffix(&path, ".pending.json");
        let state = suffix(&path, ".state.json");
        let prefix = b"committed game\n\n";
        let payload = "complete next game\n\n";
        fs::write(
            &path,
            [prefix.as_slice(), &payload.as_bytes()[..7]].concat(),
        )
        .unwrap();
        atomic_json(
            &journal,
            &Journal {
                before: prefix.len() as u64,
                round: 2,
                payload: payload.into(),
            },
        )
        .unwrap();
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        recover(&mut file, &journal, &state).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            [prefix.as_slice(), payload.as_bytes()].concat()
        );
        recover(&mut file, &journal, &state).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            [prefix.as_slice(), payload.as_bytes()].concat()
        );
        drop(file);
        fs::remove_dir_all(dir).unwrap();
    }
}
