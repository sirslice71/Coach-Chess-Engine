use coach_engine::{
    bench,
    position::{perft, Position},
    uci,
};
use std::{
    io::{self, Write},
    process::ExitCode,
    sync::{Arc, Mutex},
    time::Instant,
};

fn main() -> ExitCode {
    #[cfg(all(feature = "pext", target_arch = "x86_64"))]
    if !std::is_x86_feature_detected!("bmi2") {
        eprintln!("This PEXT build requires BMI2. Use the portable build.");
        return ExitCode::from(2);
    }
    match entry() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Coach: {error}");
            ExitCode::from(1)
        }
    }
}

fn entry() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            let stdout = Arc::new(Mutex::new(io::stdout()));
            let output: uci::Output = Arc::new(move |line| {
                if let Ok(mut out) = stdout.lock() {
                    let _ = writeln!(out, "{line}");
                    let _ = out.flush();
                }
            });
            uci::run(io::stdin().lock(), output).map_err(|e| e.to_string())
        }
        Some("bench") => {
            let depth = args
                .get(1)
                .map_or(Ok(5), |s| s.parse::<u8>())
                .map_err(|_| "invalid benchmark depth")?;
            bench::run(depth, io::stdout().lock())
        }
        Some("suite") | Some("profile") => {
            let depth = args.get(1).map_or(Ok(3), |s| s.parse::<u8>()).map_err(|_| "invalid suite depth")?;
            bench::run_suite(depth, args[0] == "profile", io::stdout().lock())
        }
        Some("king-suite") | Some("king-profile") => {
            let depth = args.get(1).map_or(Ok(3), |s| s.parse::<u8>()).map_err(|_| "invalid king suite depth")?;
            bench::run_king_suite(depth, args[0] == "king-profile", io::stdout().lock())
        }
        Some("perft") => {
            let depth = args
                .get(1)
                .ok_or("usage: coach perft DEPTH [FEN]")?
                .parse::<u8>()
                .map_err(|_| "invalid perft depth")?;
            if depth > 10 {
                return Err("perft depth must be 0..10".into());
            }
            let position = if args.len() > 2 {
                Position::from_fen(&args[2..].join(" "))?
            } else {
                Position::default()
            };
            let started = Instant::now();
            let nodes = perft(position.board(), depth);
            println!(
                "perft depth {depth} nodes {nodes} time_ms {:.3}",
                started.elapsed().as_secs_f64() * 1000.0
            );
            Ok(())
        }
        _ => {
            Err("usage: coach [bench|suite|profile|king-suite|king-profile [DEPTH] | perft DEPTH [FEN]]; no arguments starts UCI".into())
        }
    }
}
