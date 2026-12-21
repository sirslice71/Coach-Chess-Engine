//! Weights-only fine tuning. Never import Adam momentum or velocity.
use super::Shape;
#[cfg(test)]
use bullet::game::inputs::{Chess768, SparseInputType};
#[cfg(test)]
use bullet_trainer::model::ModelWeights;
#[cfg(test)]
use bulletformat::ChessBoard;
use sha2::{Digest, Sha256};
#[cfg(test)]
use std::io::Write;
use std::{fs, io::Read, path::Path};

pub fn sha256(path: &Path) -> String {
    let mut file = fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    format!("{:x}", h.finalize())
}

pub fn validate(dir: &Path, requested: Shape) -> Result<serde_json::Value, String> {
    let raw = dir.join("raw.bin");
    let quantised = dir.join("quantised.bin");
    let weights = dir.join("optimiser_state/weights.bin");
    for file in [&raw, &quantised, &weights] {
        if !file.is_file() {
            return Err(format!("Missing checkpoint file: {}", file.display()));
        }
    }
    let len = fs::metadata(&raw).map_err(|e| e.to_string())?.len();
    if len != ((771 * requested.hidden + 1) * 4) as u64 {
        return Err("Checkpoint width mismatch".into());
    }
    let q = fs::read(&quantised).map_err(|e| e.to_string())?;
    let tag_at = (771 * requested.hidden + 1) * 2;
    if q.get(tag_at..tag_at + 8) != Some(b"CoachQB=")
        || q.get(tag_at + 8..tag_at + 10) != Some(&(requested.qb as u16).to_le_bytes())
    {
        return Err("Checkpoint QB mismatch".into());
    }
    let weights_sha = sha256(&weights);
    let profile = dir.join("shape.json");
    let meta: serde_json::Value = if profile.is_file() {
        serde_json::from_reader(fs::File::open(profile).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
    } else {
        let legacy: serde_json::Value = serde_json::from_str(include_str!(
            "../checkpoint-profiles/q1536-w30-sb80-80.json"
        ))
        .unwrap();
        if legacy["weights_sha256"] != weights_sha
            || legacy["raw_sha256"] != sha256(&raw)
            || legacy["quantised_sha256"] != sha256(&quantised)
        {
            return Err("Legacy checkpoint has no verified clip metadata; require shape.json (never guess clip from weights)".into());
        }
        legacy
    };
    if meta["hidden"].as_u64() != Some(requested.hidden as u64)
        || meta["qb"].as_i64() != Some(i64::from(requested.qb))
        || meta["l1_clip"].as_f64().map(|x| (x as f32).to_bits())
            != Some(requested.l1_clip.to_bits())
    {
        return Err("Checkpoint width, QB or clip mismatch".into());
    }
    if meta["raw_sha256"] != sha256(&raw) || meta["quantised_sha256"] != sha256(&quantised) {
        return Err("Checkpoint raw/quantised SHA mismatch".into());
    }
    if meta["weights_sha256"] != weights_sha {
        return Err("Checkpoint weight SHA mismatch".into());
    }
    read_tensors(dir, requested)?;
    Ok(meta)
}

pub(crate) fn read_tensors(
    dir: &Path,
    requested: Shape,
) -> Result<std::collections::BTreeMap<String, Vec<f32>>, String> {
    // Bullet's loader otherwise accepts a file missing a tensor. Require every tensor exactly once.
    let bytes = fs::read(dir.join("optimiser_state/weights.bin")).map_err(|e| e.to_string())?;
    let mut cursor = 0;
    let mut seen = std::collections::BTreeMap::new();
    while cursor < bytes.len() {
        let n = bytes[cursor..]
            .iter()
            .position(|&b| b == b'\n')
            .ok_or("Malformed checkpoint tensor")?;
        let id = std::str::from_utf8(&bytes[cursor..cursor + n]).map_err(|e| e.to_string())?;
        cursor += n + 1;
        let size = bytes
            .get(cursor..cursor + 8)
            .ok_or("Short checkpoint tensor size")?;
        let count = u64::from_le_bytes(size.try_into().unwrap()) as usize;
        cursor += 8;
        let expected = match id {
            "l0w" => 768 * requested.hidden,
            "l0b" => requested.hidden,
            "l1w" => 2 * requested.hidden,
            "l1b" => 1,
            _ => return Err("Unknown checkpoint tensor".into()),
        };
        if count != expected || seen.contains_key(id) {
            return Err("Checkpoint tensor shape/duplicate mismatch".into());
        }
        let end = cursor
            .checked_add(count * 4)
            .ok_or("Tensor size overflow")?;
        let values = bytes.get(cursor..end).ok_or("Short checkpoint tensor")?;
        if values
            .chunks_exact(4)
            .any(|v| !f32::from_le_bytes(v.try_into().unwrap()).is_finite())
        {
            return Err("Nonfinite checkpoint weight".into());
        }
        seen.insert(
            id.to_owned(),
            values
                .chunks_exact(4)
                .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
                .collect(),
        );
        cursor = end;
    }
    if seen.len() != 4 {
        return Err("Missing checkpoint tensors".into());
    }
    Ok(seen)
}

#[cfg(test)]
pub fn record(dir: &Path, shape: Shape) {
    let metadata =
        crate::shape_metadata::TrainingMetadata::from_paths(&[], &[], "fixture").unwrap();
    crate::shape_metadata::write_saved(dir, shape, &metadata).unwrap();
}

/// Float forward pass for the CPU checkpoint equivalence gate (no CUDA kernels).
#[cfg(test)]
pub fn cpu_eval(weights: &ModelWeights, hidden: usize, fen: &str) -> f32 {
    let pos: ChessBoard = format!("{fen} | 0 | 0.5").parse().unwrap();
    let l0w = weights.get("l0w").values.f32();
    let l0b = weights.get("l0b").values.f32();
    let l1w = weights.get("l1w").values.f32();
    let l1b = weights.get("l1b").values.f32();
    let mut a = l0b.to_vec();
    let mut b = a.clone();
    Chess768.map_features(&pos, |stm, ntm| {
        for i in 0..hidden {
            a[i] += l0w[stm * hidden + i];
            b[i] += l0w[ntm * hidden + i];
        }
    });
    let mut result = l1b[0];
    for i in 0..hidden {
        result += a[i].clamp(0.0, 1.0).powi(2) * l1w[i];
        result += b[i].clamp(0.0, 1.0).powi(2) * l1w[hidden + i];
    }
    result
}

#[cfg(test)]
pub fn save_cpu_fixture(weights: &ModelWeights, dir: &Path, shape: Shape) {
    fs::create_dir_all(dir.join("optimiser_state")).unwrap();
    weights
        .write_into(&mut fs::File::create(dir.join("optimiser_state/weights.bin")).unwrap())
        .unwrap();
    let mut raw = fs::File::create(dir.join("raw.bin")).unwrap();
    for id in ["l0w", "l0b", "l1w", "l1b"] {
        for x in weights.get(id).values.f32() {
            raw.write_all(&x.to_le_bytes()).unwrap();
        }
    }
    drop(raw);
    let q = weights
        .to_quantised_buffer(&crate::saved_format(shape), true)
        .unwrap();
    fs::write(dir.join("quantised.bin"), q).unwrap();
    record(dir, shape);
}
