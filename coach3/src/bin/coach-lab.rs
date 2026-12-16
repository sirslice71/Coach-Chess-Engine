use coach_engine::{
    fixtures,
    lab::{self, Comparison},
};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("coach-lab: {error}");
            ExitCode::from(1)
        }
    }
}
fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("openings") {
        let mut seed = 1;
        let mut pairs = None;
        let mut policy = "legacy";
        let mut i = 1;
        while i < args.len() {
            let value = args.get(i + 1).ok_or("missing openings option value")?;
            match args[i].as_str() {
                "--policy" if matches!(value.as_str(), "legacy" | "smoke16") => {
                    policy = value;
                }
                "--seed" | "--pairs" => {
                    let value = value
                        .parse::<u64>()
                        .map_err(|_| "invalid openings number")?;
                    if args[i] == "--seed" {
                        seed = value;
                    } else if (1..=1000).contains(&value) {
                        pairs = Some(value as usize);
                    } else {
                        return Err("pairs must be 1..1000".into());
                    }
                }
                _ => {
                    return Err(
                        "openings options: --seed N --pairs N --policy legacy|smoke16".into(),
                    );
                }
            }
            i += 2;
        }
        let plan = if policy == "smoke16" {
            fixtures::paired_smoke_openings(seed, pairs.unwrap_or(16))?
        } else {
            fixtures::paired_openings(seed, pairs.unwrap_or(fixtures::OPENINGS.len()))
        };
        let mut out = io::stdout().lock();
        for fixture in plan {
            let fen = fixture.position()?.board().to_string();
            let fields = fen.split_whitespace().take(4).collect::<Vec<_>>().join(" ");
            writeln!(out, "{fields} id \"{}\";", fixture.id).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let mode = args.first().map(String::as_str).unwrap_or("");
    let walks = matches!(mode, "compare-walks" | "compare-policy-walks");
    let mined = matches!(mode, "compare-mined" | "compare-policy-mined");
    let king = matches!(mode, "compare-king" | "compare-policy-king");
    let mut seed = 20261215;
    let policy = matches!(
        mode,
        "compare-policy" | "compare-policy-walks" | "compare-policy-mined" | "compare-policy-king"
    );
    let exact = args.first().map(String::as_str) == Some("compare");
    if (!policy && !walks && !mined && !king && !exact) || args.len() < 4 {
        return Err("usage: coach-lab compare|compare-walks|compare-mined|compare-king|compare-policy|compare-policy-walks|compare-policy-mined|compare-policy-king REFERENCE CANDIDATE NEW_OUTPUT_DIR [--depth N] [--repeats N] [--idle-confirmed] [--seed N for walk modes]; or coach-lab openings".into());
    }
    let mut config = Comparison {
        reference: PathBuf::from(&args[1]),
        candidate: PathBuf::from(&args[2]),
        output: PathBuf::from(&args[3]),
        depth: 3,
        repeats: 1,
        idle_confirmed: false,
    };
    let mut i = 4;
    while i < args.len() {
        match args[i].as_str() {
            "--idle-confirmed" => {
                config.idle_confirmed = true;
                i += 1;
            }
            "--seed" if walks => {
                seed = args
                    .get(i + 1)
                    .ok_or("missing seed value")?
                    .parse::<u64>()
                    .map_err(|_| "invalid walk seed")?;
                i += 2;
            }
            "--depth" | "--repeats" => {
                let value = args
                    .get(i + 1)
                    .ok_or("missing option value")?
                    .parse::<usize>()
                    .map_err(|_| "invalid numeric option")?;
                if args[i] == "--depth" {
                    config.depth = u8::try_from(value).map_err(|_| "depth too large")?;
                } else {
                    config.repeats = value;
                }
                i += 2;
            }
            _ => return Err(format!("unknown option: {}", args[i])),
        }
    }
    let count = if policy && king {
        lab::compare_policy_king(&config)?
    } else if king {
        lab::compare_king(&config)?
    } else if policy && walks {
        lab::compare_policy_walks(&config, seed)?
    } else if policy && mined {
        lab::compare_policy_mined(&config)?
    } else if mined {
        lab::compare_mined(&config)?
    } else if walks {
        lab::compare_walks(&config, seed)?
    } else if policy {
        lab::compare_policy(&config)?
    } else {
        lab::compare(&config)?
    };
    if policy {
        println!("{count} policy comparisons: equal depth/scores, legal PVs, all bestmoves independently forced through reference.");
    } else {
        println!("{count} comparisons: identical depth, nodes, scores, bestmoves and legal PVs.");
    }
    if !config.idle_confirmed {
        println!("Timing is NOT performance evidence: idle machine was not confirmed.");
    }
    Ok(())
}
