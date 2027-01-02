//! Stream Bullet text into temporary, block-shuffled 32-byte Bullet records.
//! Keeps memory bounded; does not load a whole self-play corpus into RAM.
use bulletformat::{BulletFormat, ChessBoard};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn sha256(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).unwrap();
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    format!("{:x}", hash.finalize())
}
pub struct PreparedText {
    root: PathBuf,
    pub files: Vec<String>,
    pub sources: Vec<serde_json::Value>,
}
impl PreparedText {
    pub fn new(files: &[&str]) -> Self {
        Self::with_seed(files, 0x1234_5678_9abc_def0)
    }
    pub fn with_seed(files: &[&str], seed: u64) -> Self {
        assert!(!files.is_empty(), "No training text inputs");
        let mut label_caps = Vec::with_capacity(files.len());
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
            assert!(metadata["schema"] == 3, "Require schema 3 labels: {file}");
            label_caps.push(label_cap(&metadata));
            assert!(
                parent.join("COMPLETE").is_file(),
                "Datagen COMPLETE marker missing: {file}"
            );
            assert!(
                !parent.join("INCOMPLETE").exists(),
                "Datagen run is incomplete: {file}"
            );
        }
        // Trial source pools stay read-only, including on an interrupted build.
        let parent = std::env::var_os("COACH_LC0_TRIAL_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(files[0]).parent().unwrap_or(Path::new(".")).to_owned());
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = parent.join(format!(".bullet-stage-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).expect("create temporary Bullet staging directory");
        let mut prepared = Self {
            root,
            files: Vec::new(),
            sources: Vec::new(),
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
            let source_sha = sha256(Path::new(file));
            let mut seed = seed.wrapping_add(index as u64).max(1);
            let mut total = 0u64;
            for (line_no, line) in BufReader::new(File::open(file).unwrap())
                .lines()
                .enumerate()
            {
                let line = line.expect("read training text");
                let pos: ChessBoard = line
                    .parse()
                    .unwrap_or_else(|e| panic!("{file}:{}: {e}", line_no + 1));
                assert!(
                    pos.score().unsigned_abs() <= label_caps[index],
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
            assert_eq!(
                source_sha,
                sha256(Path::new(file)),
                "Selfplay source changed during staging"
            );
            prepared.sources.push(serde_json::json!({"path":fs::canonicalize(file).unwrap(),"sha256":source_sha,"rows":total}));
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

fn label_cap(metadata: &serde_json::Value) -> u16 {
    if metadata["score_units"] == "lc0-q-leela-cap-v1" {
        let spec = &metadata["label_transform"];
        assert!(
            metadata["relabelled_training_only"] == true
                && metadata["uniform_weight"] == true
                && metadata["lc0"]["nodes"] == 100
                && spec["mode"] == "lc0-q"
                && spec["input"] == "lc0_q_white"
                && spec["output"] == "leela_cp"
                && spec["cap"] == 2500,
            "Invalid lc0 Q labels"
        );
        return 2500;
    }
    if metadata["score_units"] == "wdl-logit-400-cap-1000-v1" {
        return 1000;
    }
    assert!(
        metadata["score_units"] == "raw-sf-calibrated-to-leela-cap-v1"
            && metadata["relabelled_training_only"] == true,
        "Unsupported label source"
    );
    let spec = &metadata["label_transform"];
    assert!(
        spec["input"] == "raw_stockfish_cp_white" && spec["output"] == "leela_cp",
        "Invalid raw label transform"
    );
    let cap = spec["cap"].as_u64().expect("Missing transform cap");
    assert!((1..=10000).contains(&cap), "Invalid raw label cap");
    if spec["mode"] == "scale" {
        let scale = spec["scale"].as_f64().expect("Missing raw scale");
        assert!(scale.is_finite() && (0.01..=100.0).contains(&scale));
    } else {
        assert!(spec["mode"] == "monotone", "Unknown raw transform");
        let knots = spec["knots"].as_array().expect("Missing raw map");
        assert!((2..=1000).contains(&knots.len()), "Invalid knot count");
        let mut previous = None;
        for knot in knots {
            let x = knot["input_cp"].as_f64().expect("Invalid knot input");
            let y = knot["leela_cp"].as_f64().expect("Invalid knot output");
            assert!(x.is_finite() && y.is_finite(), "Non-finite map");
            if let Some((px, py)) = previous {
                assert!(x > px && y >= py, "Non-monotone map");
            }
            previous = Some((x, y));
        }
    }
    cap as u16
}

#[test]
fn lc0_training_only_cap() {
    let meta = serde_json::json!({
        "score_units":"lc0-q-leela-cap-v1", "uniform_weight":true,
        "relabelled_training_only":true, "lc0":{"nodes":100},
        "label_transform":{"mode":"lc0-q","input":"lc0_q_white","output":"leela_cp","cap":2500}
    });
    assert_eq!(label_cap(&meta), 2500);
}
