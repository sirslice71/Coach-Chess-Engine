use std::{env, path::PathBuf, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()
        .map(|s| s.trim().to_owned())
}
fn main() {
    for path in [
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "checkpoint-profiles",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=COACH_DATAGEN_COMMIT");
    for name in ["HEAD", "packed-refs"] {
        if let Some(path) = git(&["rev-parse", "--git-path", name]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    if let Some(path) = git(&["symbolic-ref", "-q", "HEAD"])
        .and_then(|reference| git(&["rev-parse", "--git-path", &reference]))
    {
        println!("cargo:rerun-if-changed={path}");
    }
    let tracked = git(&["ls-files", "--error-unmatch", "Cargo.toml", "src/main.rs"]).is_some();
    let commit = tracked
        .then(|| git(&["rev-parse", "HEAD"]))
        .flatten()
        .or_else(|| env::var("COACH_DATAGEN_COMMIT").ok())
        .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or_else(|| "unknown".into());
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dirty = Command::new("git")
        .args(["diff", "--quiet", "HEAD", "--", "."])
        .current_dir(root)
        .status()
        .map_or(true, |s| !s.success());
    println!("cargo:rustc-env=COACH_TRAINER_COMMIT={commit}");
    println!("cargo:rustc-env=COACH_TRAINER_DIRTY={dirty}");
}
