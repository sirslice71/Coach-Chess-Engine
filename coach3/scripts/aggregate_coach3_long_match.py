"""Aggregate disjoint fully validated batches; no engines are run."""
import json
import subprocess
import sys
from pathlib import Path
from validate_coach2_comparison import games, read_epd, require, summarize

PIN = "38ed55f51395ba6ae4ee97512aea7725664bf33f"
REFERENCE = "efc9907e55ab2f4550b71d1cc767c6eb3c0932dd"


def main():
    root, out = Path(sys.argv[1]), Path(sys.argv[2])
    require(not out.exists(), "Refusing reused result directory")
    directories = sorted(root.glob("coach3-long-shard-*"),
                         key=lambda p: int(p.name.rsplit("-", 1)[1]))
    require(len(directories) == 2, "Need both batches")
    configs, validations, pgns, openings = [], [], [], []
    for offset, directory in zip([0, 25], directories):
        subprocess.run([sys.executable, str(Path(__file__).with_name("validate_coach2_comparison.py")),
                        str(directory), "--games", "50", "--base-seconds", "60",
                        "--increment-seconds", "0.6"], check=True)
        config = json.loads((directory / "config.json").read_text(encoding="utf-8-sig"))
        require(config["coach3SourceCommit"] == PIN and config["coach2Commit"] == REFERENCE,
                "Wrong engine source")
        require(config["openingOffset"] == offset and config["games"] == 50, "Wrong batch")
        require(config["ponder"] is False and config["openingVariety"] is False, "Wrong options")
        configs.append(config)
        validations.append(json.loads((directory / "validation.json").read_text()))
        pgns.append((directory / "match.pgn").read_text(encoding="utf-8-sig").strip())
        openings.append((directory / "openings.epd").read_text(encoding="ascii"))
    starts = read_epd("".join(openings))
    require(len(starts) == 50, "Need 50 distinct starts")
    combined = "\n\n".join(pgns) + "\n"
    result = games(combined, starts, 150)
    require(result["games"] == 100, "Need all 100 games")
    report = dict(status="PASS", coach3Source=PIN, coach2Source=REFERENCE,
                  timeControl="60+0.6", hashMb=256, concurrency=1,
                  execution="Two sequential dedicated-runner batches of50,25 paired starts each",
                  games=result["games"], coach3=result["coach3"], summary=summarize(result),
                  failures=dict(timeLosses=0, crashes=0, illegalMoves=0, rejectedCommands=0),
                  validationCorrection=dict(originalRun=49955976271, originalFailure="New first-clock assertion incorrectly expected60000", correctedRule="CuteChess1.5.1 initializes base+increment=60600;exact assertion,no tolerance change", upstream="https://github.com/cutechess/cutechess/blob/v1.5.1/projects/lib/src/timecontrol.cpp", rerunGames=False),
                  configs=configs, batchValidations=validations,
                  prior=dict(source="54fd41c", wins=39, draws=6, losses=3, games=48,
                             timeControl="8+0.08", score=0.875),
                  limitations="Descriptive paired-score normal95% interval, not precise Elo or default promotion. Different clock,26 additional starts and newer transparent-optimization source;not a clock-only causal experiment.")
    out.mkdir(parents=True)
    (out / "match.pgn").write_text(combined, encoding="utf-8")
    (out / "openings.epd").write_text("".join(openings), encoding="ascii")
    (out / "summary.json").write_text(json.dumps(report, indent=2) + "\n")
    score, tally = report["summary"], result["coach3"]
    low, high = score["coach3EloInterval95"]
    md = f"""# Coach3 Versus Released Coach2: 100 Games At 60+0.6

- Coach3 source:{PIN};binary coach2-uci,--features coach2-search.
- Coach2 source:{REFERENCE},released v2.0.0,unmodified Node24.
- Hash256MB both;one game at a time;no pondering;OpeningVariety off;
  zero time margin;150-move cap;pinned CuteChess1.5.1;50 unique paired starts.
- Coach3:**{tally['wins']} wins,{tally['draws']} draws,{tally['losses']} losses**.
- Score:**{100 * score['coach3Score']:.2f}%**.
- Elo estimate:**{score['coach3EloEstimate']}**,approximate95% interval
  **[{low},{high}]** using opening-pair score variance.
- Time losses/crashes/illegal moves/rejected commands:**0/0/0/0**.
- Validation:PASS,all100PGN games replayed;every protocol position,PV,bestmove,
  pairedstart,color,increment,initialclock,Hash and engine-setting check passed.

## Validation Correction\n\nOriginal match job postchecks failed because the new validator expected\n60000ms at the first move. CuteChess1.5.1 initializes Fischer clocks with\nbase plus one increment:60600ms. Saved transcripts were revalidated with\nthat exact upstream rule;no clock tolerance was widened and no games replayed.\n\n## Comparison And Limits

Earlier8+0.08 result:39W/6D/3L,87.5%,48games at54fd41c.
This run reuses those24 starts and adds26,once per color.
Source now38ed55f includes transparent speed work;hosts also differ.
Do not attribute score difference solely to clock,combine both samples as
independent evidence,claim a precise rating or promote defaults.

PGN:match.pgn. Full configs,per-batch protocol stats and confidence
calculation:summary.json. Raw protocol transcripts retained in workflow
artifacts for7days;no engine or test-tool binaries committed.
"""
    (out / "SUMMARY.md").write_text(md, encoding="utf-8")
    print(json.dumps({key: report[key] for key in ["status", "coach3", "summary", "failures"]}, indent=2))


if __name__ == "__main__":
    main()
