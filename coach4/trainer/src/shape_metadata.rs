//! Checkpoint provenance and CPU-only legacy export verification.
use crate::{Shape, checkpoint};
use bullet::game::inputs::{Chess768, SparseInputType};
use bullet_trainer::model::QuantTarget;
use bulletformat::ChessBoard;
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

const FENS: [&str; 6] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
    "r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 7",
    "r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 b - - 0 7",
    "4k3/8/3p4/4P3/8/8/4K3/8 b - - 0 20",
    "7k/8/8/8/8/8/P7/K7 w - - 0 1",
];
const MAX_EVAL_ERROR_CP: f64 = 25.0;

pub struct TrainingMetadata {
    data_files: Vec<Value>,
    trainer_commit: Option<String>,
    trainer_dirty: Option<bool>,
    origin: &'static str,
}
impl TrainingMetadata {
    pub fn from_paths(base: &[&str], own: &[String], kind: &str) -> Result<Self, String> {
        let mut data_files = Vec::new();
        for (path, role) in base
            .iter()
            .map(|p| (*p, kind))
            .chain(own.iter().map(|p| (p.as_str(), "selfplay_text")))
        {
            let file = Path::new(path)
                .canonicalize()
                .map_err(|e| format!("{path}: {e}"))?;
            data_files.push(json!({"path":file,"sha256":checkpoint::sha256(&file),"role":role}));
        }
        Ok(Self {
            data_files,
            trainer_commit: build_commit(),
            trainer_dirty: Some(env!("COACH_TRAINER_DIRTY") == "true"),
            origin: "trainer_save",
        })
    }
    pub fn legacy(data: &[&str], commit: Option<String>) -> Result<Self, String> {
        let mut meta = Self::from_paths(data, &[], "user_supplied_historical_data")?;
        if commit
            .as_ref()
            .is_some_and(|value| value.len() != 40 || !value.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("Historical trainer commit must be a full 40-digit Git SHA".into());
        }
        meta.trainer_commit = commit;
        meta.trainer_dirty = None;
        meta.origin = "legacy_user_declared_shape";
        Ok(meta)
    }
}
fn build_commit() -> Option<String> {
    let commit = env!("COACH_TRAINER_COMMIT");
    if commit == "unknown" {
        None
    } else {
        Some(commit.to_owned())
    }
}

fn scalar(weights: &[f64], hidden: usize, fen: &str) -> Result<f64, String> {
    let pos: ChessBoard = format!("{fen} | 0 | 0.5")
        .parse()
        .map_err(|e| format!("FEN: {e:?}"))?;
    let mut features = Vec::new();
    Chess768.map_features(&pos, |a, b| features.push((a, b)));
    let bias = 768 * hidden;
    let output = 769 * hidden;
    let mut value = weights[771 * hidden];
    for i in 0..hidden {
        let mut a = weights[bias + i];
        let mut b = a;
        for &(stm, ntm) in &features {
            a += weights[stm * hidden + i];
            b += weights[ntm * hidden + i];
        }
        value += a.clamp(0.0, 1.0).powi(2) * weights[output + i];
        value += b.clamp(0.0, 1.0).powi(2) * weights[output + hidden + i];
    }
    Ok(value * f64::from(crate::SCALE))
}

fn verify(dir: &Path, shape: Shape) -> Result<Vec<Value>, String> {
    let count = 771 * shape.hidden + 1;
    let raw = fs::read(dir.join("raw.bin")).map_err(|e| format!("raw.bin: {e}"))?;
    let quant = fs::read(dir.join("quantised.bin")).map_err(|e| format!("quantised.bin: {e}"))?;
    if raw.len() != count * 4 {
        return Err("raw.bin size does not match width".into());
    }
    let expected_size = (count * 2 + 10).div_ceil(64) * 64;
    if quant.len() != expected_size {
        return Err(format!(
            "quantised.bin size: expected {expected_size}, got {}",
            quant.len()
        ));
    }
    let tensors = checkpoint::read_tensors(dir, shape)?;
    let mut floats = Vec::with_capacity(count);
    for id in ["l0w", "l0b", "l1w", "l1b"] {
        floats.extend_from_slice(&tensors[id]);
    }
    for (word, weight) in raw.chunks_exact(4).zip(&floats) {
        if f32::from_le_bytes(word.try_into().unwrap()).to_bits() != weight.to_bits() {
            return Err("raw.bin and optimiser weights disagree".into());
        }
    }
    if floats[769 * shape.hidden..]
        .iter()
        .any(|v| v.abs() > shape.l1_clip + 1e-6)
    {
        return Err("Output weights exceed the declared clip".into());
    }
    let mut expected = Vec::with_capacity(expected_size);
    let mut dequantised = Vec::with_capacity(count);
    let mut offset = 0;
    for (n, scale) in [
        (769 * shape.hidden, crate::QA),
        (2 * shape.hidden, shape.qb),
        (1, crate::QA * shape.qb),
    ] {
        let values = &floats[offset..offset + n];
        expected.extend(
            QuantTarget::I16(scale)
                .quantise(true, values)
                .map_err(|e| e.to_string())?,
        );
        for word in quant[offset * 2..(offset + n) * 2].chunks_exact(2) {
            dequantised
                .push(f64::from(i16::from_le_bytes(word.try_into().unwrap())) / f64::from(scale));
        }
        offset += n;
    }
    expected.extend(shape.tag());
    let padding = expected_size - expected.len();
    expected.extend(b"bullet".iter().copied().cycle().take(padding));
    if expected != quant {
        return Err(
            "quantised.bin differs from exact Bullet requantisation, QB tag or padding".into(),
        );
    }
    let raw_values: Vec<f64> = floats.into_iter().map(f64::from).collect();
    let mut evaluations = Vec::new();
    for fen in FENS {
        let raw_cp = scalar(&raw_values, shape.hidden, fen)?;
        let quantised_cp = scalar(&dequantised, shape.hidden, fen)?;
        let difference_cp = (raw_cp - quantised_cp).abs();
        if !raw_cp.is_finite() || !quantised_cp.is_finite() || difference_cp > MAX_EVAL_ERROR_CP {
            return Err(format!(
                "raw/quantised eval mismatch: {fen}: {raw_cp:.4} vs {quantised_cp:.4} cp"
            ));
        }
        evaluations.push(json!({"fen":fen,"raw_cp":raw_cp,"quantised_cp":quantised_cp,"difference_cp":difference_cp}));
    }
    Ok(evaluations)
}

fn document(
    dir: &Path,
    shape: Shape,
    metadata: &TrainingMetadata,
    evaluations: Option<Vec<Value>>,
) -> Value {
    json!({
        "schema":1,"hidden":shape.hidden,"width":shape.hidden,"qb":shape.qb,"l1_clip":shape.l1_clip,
        "input_features":{"name":"Chess768","count":768,"perspectives":2,"activation":"SCReLU","output_buckets":1},
        "data_files":metadata.data_files,"data_provenance_known":!metadata.data_files.is_empty(),
        "trainer_commit":metadata.trainer_commit,"trainer_dirty":metadata.trainer_dirty,
        "verification_commit":build_commit(),"origin":metadata.origin,
        "clip_provenance":if metadata.origin == "trainer_save" {"actual_trainer_configuration"}else{"user_declared; compatibility_checked_not_historically_inferred"},
        "weights_sha256":checkpoint::sha256(&dir.join("optimiser_state/weights.bin")),
        "raw_sha256":checkpoint::sha256(&dir.join("raw.bin")),
        "quantised_sha256":checkpoint::sha256(&dir.join("quantised.bin")),
        "verification":evaluations.map(|rows| json!({"exact_requantisation":true,"eval_tolerance_cp":MAX_EVAL_ERROR_CP,"evaluations":rows}))
    })
}

pub fn write_saved(dir: &Path, shape: Shape, metadata: &TrainingMetadata) -> Result<(), String> {
    let value = document(dir, shape, metadata, None);
    fs::write(
        dir.join("shape.json"),
        serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn make_legacy(dir: &Path, shape: Shape, metadata: &TrainingMetadata) -> Result<Value, String> {
    let path = dir.join("shape.json");
    if path.exists() {
        return Err("shape.json already exists; refusing to overwrite".into());
    }
    let names = [
        ("raw.bin", "raw_sha256"),
        ("quantised.bin", "quantised_sha256"),
        ("optimiser_state/weights.bin", "weights_sha256"),
    ];
    for (name, _) in names {
        if !dir.join(name).is_file() {
            return Err(format!("Missing checkpoint file: {name}"));
        }
    }
    let before: Vec<String> = names
        .iter()
        .map(|(name, _)| checkpoint::sha256(&dir.join(name)))
        .collect();
    let value = document(dir, shape, metadata, Some(verify(dir, shape)?));
    for ((name, field), hash) in names.iter().zip(&before) {
        if value[*field].as_str() != Some(hash.as_str())
            || checkpoint::sha256(&dir.join(name)) != *hash
        {
            return Err("Checkpoint files changed during verification; refusing metadata".into());
        }
    }
    // All validation happens before create_new, which also protects a concurrent creator.
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(e.to_string());
    }
    Ok(value)
}

pub fn legacy_command(args: &crate::Args) -> Result<(), String> {
    let dir = args.rest.first().ok_or("Missing checkpoint directory")?;
    for flag in ["--hidden", "--qb", "--l1-clip"] {
        if args.value(flag).is_none() {
            return Err(format!("Legacy metadata requires explicit {flag}"));
        }
    }
    let shape = Shape::from_args(args);
    if crate::QA.checked_mul(shape.qb).is_none() {
        return Err("QB overflows the checkpoint's i16 quantisation scale".into());
    }
    let paths = args.values("--data");
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let metadata = TrainingMetadata::legacy(&refs, args.value("--trainer-commit"))?;
    let value = make_legacy(Path::new(dir), shape, &metadata)?;
    println!(
        "shape.json verified and written: {}",
        Path::new(dir).join("shape.json").display()
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&value["verification"]).unwrap()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    fn folder() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "coach-shape-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    fn shape() -> Shape {
        Shape {
            hidden: 16,
            qb: 128,
            l1_clip: 0.99,
        }
    }
    fn fixture(root: &Path) {
        fs::create_dir_all(root).unwrap();
        let meta = TrainingMetadata::from_paths(&[], &[], "fixture").unwrap();
        crate::save_shape_test_checkpoint(root, shape(), &meta);
    }
    #[test]
    fn every_save_in_external_out_has_shape_data_hashes_and_build_commit() {
        let root = folder();
        fs::create_dir_all(&root).unwrap();
        let mut files = Vec::new();
        for name in ["jan.binpack", "feb.binpack", "selfplay.txt"] {
            let path = root.join(name);
            fs::write(&path, name).unwrap();
            files.push(path.to_str().unwrap().to_owned());
        }
        let meta = TrainingMetadata::from_paths(
            &[&files[0], &files[1]],
            &[files[2].clone()],
            "leela_binpack",
        )
        .unwrap();
        for name in [
            "outside-default-checkpoints/custom-out/net-10",
            "outside-default-checkpoints/custom-out/net-11",
        ] {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            crate::save_shape_test_checkpoint(&dir, shape(), &meta);
            let value = checkpoint::validate(&dir, shape()).unwrap();
            assert_eq!(value["width"], 16);
            assert_eq!(value["hidden"], 16);
            assert_eq!(value["qb"], 128);
            assert_eq!(value["input_features"]["name"], "Chess768");
            assert_eq!(value["input_features"]["count"], 768);
            assert_eq!(value["input_features"]["perspectives"], 2);
            assert_eq!(value["data_files"].as_array().unwrap().len(), 3);
            for (i, path) in files.iter().enumerate() {
                assert_eq!(
                    value["data_files"][i]["sha256"],
                    checkpoint::sha256(Path::new(path))
                );
            }
            assert_eq!(value["trainer_commit"], json!(build_commit()));
            assert_eq!(value["origin"], "trainer_save");
            assert_eq!(value["clip_provenance"], "actual_trainer_configuration");
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_round_trip_checks_all_exports_and_never_overwrites() {
        let root = folder();
        fixture(&root);
        let before = [
            checkpoint::sha256(&root.join("raw.bin")),
            checkpoint::sha256(&root.join("quantised.bin")),
            checkpoint::sha256(&root.join("optimiser_state/weights.bin")),
        ];
        fs::remove_file(root.join("shape.json")).unwrap();
        let meta = TrainingMetadata::legacy(&[], None).unwrap();
        let value = make_legacy(&root, shape(), &meta).unwrap();
        assert_eq!(value["verification"]["exact_requantisation"], true);
        assert_eq!(
            value["verification"]["evaluations"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        assert!(value["trainer_commit"].is_null());
        assert!(!value["data_provenance_known"].as_bool().unwrap());
        assert_eq!(value["origin"], "legacy_user_declared_shape");
        assert!(checkpoint::validate(&root, shape()).is_ok());
        let saved = fs::read(root.join("shape.json")).unwrap();
        assert!(make_legacy(&root, shape(), &meta).is_err());
        assert_eq!(saved, fs::read(root.join("shape.json")).unwrap());
        assert_eq!(
            before,
            [
                checkpoint::sha256(&root.join("raw.bin")),
                checkpoint::sha256(&root.join("quantised.bin")),
                checkpoint::sha256(&root.join("optimiser_state/weights.bin"))
            ]
        );
        if let Some(out) = std::env::var_os("COACH_SHAPE_FIXTURE") {
            let out = std::path::PathBuf::from(out);
            assert!(!out.exists(), "CLI fixture output already exists");
            fs::create_dir_all(out.join("optimiser_state")).unwrap();
            for file in ["raw.bin", "quantised.bin", "optimiser_state/weights.bin"] {
                fs::copy(root.join(file), out.join(file)).unwrap();
            }
            fs::write(out.join("source.binpack"), "synthetic fixture data").unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_refuses_size_tag_tampering_raw_weight_disagreement_and_clip() {
        let root = folder();
        fixture(&root);
        fs::remove_file(root.join("shape.json")).unwrap();
        let meta = TrainingMetadata::legacy(&[], None).unwrap();
        for file in ["quantised.bin", "raw.bin", "optimiser_state/weights.bin"] {
            let path = root.join(file);
            let original = fs::read(&path).unwrap();
            let mut bad = original.clone();
            bad.pop();
            fs::write(&path, &bad).unwrap();
            assert!(make_legacy(&root, shape(), &meta).is_err());
            assert!(!root.join("shape.json").exists());
            fs::write(&path, &original).unwrap();
        }
        let path = root.join("quantised.bin");
        let original = fs::read(&path).unwrap();
        for offset in [0, (771 * 16 + 1) * 2 + 8] {
            let mut bad = original.clone();
            bad[offset] ^= 1;
            fs::write(&path, &bad).unwrap();
            assert!(make_legacy(&root, shape(), &meta).is_err());
            fs::write(&path, &original).unwrap();
        }
        assert!(
            make_legacy(
                &root,
                Shape {
                    l1_clip: 0.00001,
                    ..shape()
                },
                &meta
            )
            .is_err()
        );
        assert!(make_legacy(&root, Shape { qb: 64, ..shape() }, &meta).is_err());
        assert!(!root.join("shape.json").exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn eval_disagreement_even_with_exact_export_is_refused() {
        let root = folder();
        fs::create_dir_all(root.join("optimiser_state")).unwrap();
        let h = 16;
        let mut flat = Vec::new();
        let mut encoded = Vec::new();
        let mut q = Vec::new();
        for (id, values, scale) in [
            ("l0w", vec![0.0f32; 768 * h], crate::QA),
            ("l0b", vec![0.5; h], crate::QA),
            ("l1w", vec![0.99; 2 * h], 128),
            ("l1b", vec![0.0; 1], crate::QA * 128),
        ] {
            encoded.extend_from_slice(id.as_bytes());
            encoded.push(b'\n');
            encoded.extend_from_slice(&(values.len() as u64).to_le_bytes());
            for value in &values {
                encoded.extend_from_slice(&value.to_le_bytes());
                flat.extend_from_slice(&value.to_le_bytes());
            }
            q.extend(QuantTarget::I16(scale).quantise(true, &values).unwrap());
        }
        q.extend(shape().tag());
        let pad = q.len().div_ceil(64) * 64 - q.len();
        q.extend(b"bullet".iter().copied().cycle().take(pad));
        fs::write(root.join("raw.bin"), flat).unwrap();
        fs::write(root.join("quantised.bin"), q).unwrap();
        fs::write(root.join("optimiser_state/weights.bin"), encoded).unwrap();
        let err = make_legacy(
            &root,
            shape(),
            &TrainingMetadata::legacy(&[], None).unwrap(),
        )
        .unwrap_err();
        assert!(err.contains("eval mismatch"), "{err}");
        assert!(!root.join("shape.json").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
