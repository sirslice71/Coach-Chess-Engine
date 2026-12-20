//! Read-only audit bridge: exactly the production teacher and label conversion.
use super::{error, score_units, uci, Pos, Result};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::Path;

pub(super) fn row(fen: &str, label: &uci::Label) -> Result<Value> {
    let pos = Pos::from_fen(fen).map_err(|e| error(e.0))?;
    let mut wdl = label.wdl_stm;
    if !pos.white_to_move() {
        if let Some(values) = wdl.as_mut() {
            values.swap(0, 2);
        }
    }
    let sign = pos.side_sign();
    let cp = label.cp_stm.map(|v| v * sign);
    let mate = label.mate_stm.map(|v| v * sign);
    let p = wdl.map(|v| (f64::from(v[0]) + 0.5 * f64::from(v[1])) / 1000.0);
    let logit =
        p.and_then(|p| (p > 0.0 && p < 1.0).then(|| score_units::SCALE * (p / (1.0 - p)).ln()));
    Ok(json!({
        "schema3_label_white": wdl.map(|v| score_units::from_wdl_scaled(v, 1.0)),
        "new_logit_white": logit, "sf_expected_white": p,
        "raw_sf_white_cp": cp, "sf_mate_white": mate,
        "sf_w": wdl.map(|v| v[0]), "sf_d": wdl.map(|v| v[1]),
        "sf_l": wdl.map(|v| v[2]), "sf_nodes": label.nodes
    }))
}

pub(super) fn run(args: &[String]) -> Result<()> {
    if args.len() != 3 || args[0] != "--audit-teacher" {
        return Err(error(
            "Use --audit-teacher <Stockfish 19 executable> <nodes>",
        ));
    }
    let nodes: u64 = args[2].parse()?;
    if nodes == 0 {
        return Err(error("Audit teacher nodes must be positive"));
    }
    let mut teacher = uci::Teacher::new(Path::new(&args[1]), 16)?;
    let mut output = std::io::stdout().lock();
    writeln!(
        output,
        "{}",
        json!({"ready": true, "name": teacher.name,
        "path": "datagen::uci::Teacher::label + score_units::from_wdl_scaled"})
    )?;
    output.flush()?;
    for line in std::io::stdin().lock().lines() {
        let fen: String = serde_json::from_str(&line?)?;
        Pos::from_fen(&fen).map_err(|e| error(e.0))?;
        let label = teacher.label(&fen, nodes)?;
        writeln!(output, "{}", row(&fen, &label)?)?;
        output.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn committed_fixture_audit_equals_datagen_with_final_bound_rows() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../coach4/datagen/test-fixtures/leela-january/decoded-64.json"
        ))
        .unwrap();
        for entry in fixture["rows"].as_array().unwrap() {
            let fen = entry["fen"].as_str().unwrap();
            let lines = [
                "info depth 5 score cp 43 wdl 250 650 100 nodes 100".to_string(),
                "info depth 6 score cp 2000 lowerbound wdl 1000 0 0 nodes 50000".into(),
                "info depth 6 score cp -2000 upperbound wdl 0 0 1000 nodes 50001".into(),
                "bestmove a2a3".into(),
            ];
            let label = uci::parse_label(&lines).unwrap();
            assert_eq!(label.cp_stm, Some(43));
            let white = fen.split_whitespace().nth(1) == Some("w");
            let wdl = if white {
                [250, 650, 100]
            } else {
                [100, 650, 250]
            };
            let audit = row(fen, &label).unwrap();
            // The production training path's orientation and converter.
            assert_eq!(
                audit["schema3_label_white"],
                score_units::from_wdl_scaled(wdl, 1.0)
            );
            assert_eq!(audit["raw_sf_white_cp"], if white { 43 } else { -43 });
            assert_eq!(audit["sf_nodes"], 50001);
        }
        assert!(uci::parse_label(&["info score cp 500 lowerbound wdl 1000 0 0".into()]).is_err());
    }
}
