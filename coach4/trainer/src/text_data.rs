//! Stream Bullet text into temporary, block-shuffled 32-byte Bullet records.
//! Keeps memory bounded; does not load a whole self-play corpus into RAM.
use bulletformat::{BulletFormat, ChessBoard};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct PreparedText {
    root: PathBuf,
    pub files: Vec<String>,
}
impl PreparedText {
    pub fn new(files: &[&str]) -> Self {
        assert!(!files.is_empty(), "No training text inputs");
        for file in files {
            let parent = Path::new(file).parent().unwrap_or(Path::new("."));
            let metadata_path = parent.join("metadata.json");
            let metadata: serde_json::Value = serde_json::from_reader(
                File::open(&metadata_path)
                    .unwrap_or_else(|e| panic!("{}: {e}", metadata_path.display())),
            )
            .expect("read datagen metadata");
            let scale = metadata["policy"]
                .get("label_scale")
                .map(|v| v.as_f64().expect("Invalid label scale"))
                .unwrap_or(1.0);
            assert!(
                scale.is_finite() && (0.01..=100.0).contains(&scale),
                "Invalid label scale"
            );
            assert!(
                metadata["schema"] == 3 && metadata["score_units"] == "wdl-logit-400-cap-1000-v1",
                "Pre-score-unit dataset refused: require schema 3 WDL/logit-400 labels: {file}"
            );
            assert!(
                parent.join("COMPLETE").is_file(),
                "Datagen COMPLETE marker missing: {file}"
            );
            assert!(
                !parent.join("INCOMPLETE").exists(),
                "Datagen run is incomplete: {file}"
            );
        }
        let parent = Path::new(files[0]).parent().unwrap_or(Path::new("."));
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = parent.join(format!(".bullet-stage-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).expect("create temporary Bullet staging directory");
        let mut prepared = Self {
            root,
            files: Vec::new(),
        };
        for (index, file) in files.iter().enumerate() {
            let parent = Path::new(file).parent().unwrap_or(Path::new("."));
            assert!(
                !parent.join("INCOMPLETE").exists(),
                "Datagen run is incomplete: {file}"
            );
            let path = prepared.root.join(format!("{index}.bullet"));
            let mut output = BufWriter::new(File::create(&path).unwrap());
            let mut buffer = Vec::<ChessBoard>::with_capacity(1_048_576);
            let mut seed = 0x1234_5678_9abc_def0u64.wrapping_add(index as u64);
            let mut total = 0;
            for (line_no, line) in BufReader::new(File::open(file).unwrap())
                .lines()
                .enumerate()
            {
                let line = line.expect("read training text");
                let pos: ChessBoard = line
                    .parse()
                    .unwrap_or_else(|e| panic!("{file}:{}: {e}", line_no + 1));
                assert!(
                    pos.score().unsigned_abs() <= 1000,
                    "Training score exceeds schema 3 cap: {file}:{}",
                    line_no + 1
                );
                buffer.push(pos);
                total += 1;
                if buffer.len() == buffer.capacity() {
                    flush(&mut buffer, &mut output, &mut seed);
                }
            }
            flush(&mut buffer, &mut output, &mut seed);
            output.flush().unwrap();
            assert!(total > 0, "Empty training text: {file}");
            eprintln!(
                "text: {file}: {total} rows -> {} (temporary; block shuffle, 32 MB max)",
                path.display()
            );
            prepared.files.push(path.to_string_lossy().into_owned());
        }
        prepared
    }
}
fn flush(data: &mut Vec<ChessBoard>, output: &mut BufWriter<File>, seed: &mut u64) {
    for i in (1..data.len()).rev() {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        data.swap(i, (*seed % (i as u64 + 1)) as usize);
    }
    ChessBoard::write_to_bin(output, data).expect("write temporary Bullet records");
    data.clear();
}
impl Drop for PreparedText {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
