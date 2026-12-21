//! Dashboard state is committed only at optimizer superbatch boundaries.
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub struct Progress {
    path: PathBuf,
    value: Value,
}

impl Progress {
    pub fn start(
        out: &Path,
        id: &str,
        start: usize,
        total: usize,
        resume: bool,
    ) -> io::Result<Self> {
        if start == 0 || start > total {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid progress schedule",
            ));
        }
        fs::create_dir_all(out)?;
        let path = out.join(format!("{id}.progress.json"));
        let now = utc(SystemTime::now());
        let mut started = now.clone();
        if resume {
            match fs::read(&path) {
                Ok(bytes) => {
                    let old: Value = serde_json::from_slice(&bytes)?;
                    if old["id"] != id || old["started_utc"].as_str().is_none() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "Invalid resumed progress",
                        ));
                    }
                    started = old["started_utc"].as_str().unwrap().to_owned();
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let progress = Self {
            path,
            value: json!({
                "id": id, "superbatch": start - 1, "superbatches": total,
                "started_utc": started, "updated_utc": now,
                "seconds_last_superbatch": 0.0, "loss": null
            }),
        };
        progress.write()?;
        Ok(progress)
    }

    pub fn completed(&mut self, superbatch: usize, seconds: Duration, loss: f32) -> io::Result<()> {
        let previous = self.value["superbatch"].as_u64().unwrap();
        let total = self.value["superbatches"].as_u64().unwrap();
        if superbatch as u64 != previous + 1 || superbatch as u64 > total {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Out-of-order superbatch completion",
            ));
        }
        let old = self.value.clone();
        self.value["superbatch"] = json!(superbatch);
        self.value["updated_utc"] = json!(utc(SystemTime::now()));
        self.value["seconds_last_superbatch"] = json!(seconds.as_secs_f64());
        self.value["loss"] = if loss.is_finite() {
            json!(loss)
        } else {
            Value::Null
        };
        if let Err(e) = self.write() {
            self.value = old;
            return Err(e);
        }
        Ok(())
    }

    fn write(&self) -> io::Result<()> {
        let tmp = self.path.with_extension("json.tmp");
        let result = (|| {
            let mut file = File::create(&tmp)?;
            file.write_all(&serde_json::to_vec_pretty(&self.value)?)?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            drop(file);
            replace(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    // Windows can briefly deny rename while a dashboard reader has the old file open.
    // Retry the atomic operation itself; never delete the destination.
    for attempt in 0..100 {
        // REPLACE_EXISTING | WRITE_THROUGH.
        let ok = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) };
        if ok != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if attempt == 99 || !matches!(error.raw_os_error(), Some(5 | 32 | 33)) {
            return Err(error);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    unreachable!()
}

fn utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .expect("clock before 1970")
        .as_secs();
    let mut days = seconds / 86400;
    let mut year = 1970u64;
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    loop {
        let length = if leap(year) { 366 } else { 365 };
        if days < length {
            break;
        }
        days -= length;
        year += 1;
    }
    let months = [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 0;
    while days >= months[month] {
        days -= months[month];
        month += 1;
    }
    let day_seconds = seconds % 86400;
    format!(
        "{year:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        month + 1,
        days + 1,
        day_seconds / 3600,
        day_seconds / 60 % 60,
        day_seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!(
            "coach-progress-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    fn read(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }
    #[test]
    fn contents_atomic_replace_and_failed_write_preserves_old_file() {
        let dir = folder();
        let mut p = Progress::start(&dir, "net", 1, 8, false).unwrap();
        let path = dir.join("net.progress.json");
        let initial = read(&path);
        assert_eq!(initial.as_object().unwrap().len(), 7);
        assert_eq!(initial["id"], "net");
        assert_eq!(initial["superbatch"], 0);
        assert_eq!(initial["superbatches"], 8);
        assert!(initial["loss"].is_null());
        assert_eq!(initial["seconds_last_superbatch"], 0.0);
        assert_eq!(initial["started_utc"], initial["updated_utc"]);
        assert!(initial["updated_utc"].as_str().unwrap().ends_with('Z'));
        p.completed(1, Duration::from_millis(1250), 0.25).unwrap();
        let saved = read(&path);
        assert_eq!(saved["superbatch"], 1);
        assert_eq!(saved["seconds_last_superbatch"], 1.25);
        assert_eq!(saved["loss"], 0.25);
        assert_eq!(saved["started_utc"], initial["started_utc"]);
        let tmp = dir.join("net.progress.json.tmp");
        assert!(!tmp.exists());
        fs::create_dir(&tmp).unwrap();
        assert!(p.completed(2, Duration::from_secs(2), 0.5).is_err());
        assert_eq!(read(&path), saved);
        fs::remove_dir(&tmp).unwrap();
        p.completed(2, Duration::from_secs(2), 0.5).unwrap();
        assert_eq!(read(&path)["superbatch"], 2);
        assert!(!tmp.exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn resume_uses_start_not_stale_count_and_init_is_fresh() {
        let dir = folder();
        let mut p = Progress::start(&dir, "net", 1, 80, false).unwrap();
        p.value["started_utc"] = json!("2026-01-01T00:00:00Z");
        p.value["superbatch"] = json!(70);
        p.write().unwrap();
        let mut resumed = Progress::start(&dir, "net", 41, 80, true).unwrap();
        assert_eq!(resumed.value["superbatch"], 40);
        assert_eq!(resumed.value["started_utc"], "2026-01-01T00:00:00Z");
        resumed
            .completed(41, Duration::from_secs(12), 0.125)
            .unwrap();
        assert!(resumed.completed(43, Duration::ZERO, 0.1).is_err());
        let fresh = Progress::start(&dir, "new-finetune", 1, 8, false).unwrap();
        assert_eq!(fresh.value["superbatch"], 0);
        assert_eq!(fresh.value["superbatches"], 8);
        assert_ne!(fresh.value["started_utc"], resumed.value["started_utc"]);
        let explicit_start = Progress::start(&dir, "legacy", 11, 40, true).unwrap();
        assert_eq!(explicit_start.value["superbatch"], 10);
        assert!(Progress::start(&dir, "bad", 0, 8, false).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn replacement_never_exposes_missing_or_partial_json() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let dir = folder();
        let mut p = Progress::start(&dir, "net", 1, 100, false).unwrap();
        let path = p.path.clone();
        let done = Arc::new(AtomicBool::new(false));
        let stop = done.clone();
        let reader = std::thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                let row = read(&path);
                assert!(row["superbatch"].as_u64().unwrap() <= 100);
            }
        });
        for sb in 1..=100 {
            p.completed(sb, Duration::from_millis(10), 0.2).unwrap();
        }
        done.store(true, Ordering::Release);
        reader.join().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn utc_epoch_leap_day_and_century() {
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(951827696)),
            "2000-02-29T12:34:56Z"
        );
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(4107542400)),
            "2100-03-01T00:00:00Z"
        );
    }
}
