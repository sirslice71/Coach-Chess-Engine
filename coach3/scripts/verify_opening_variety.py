"""Check exact released options/errors/book output and legal search fallthrough."""
import argparse
import hashlib
import json
from pathlib import Path
from verify_coach2_uci import Engine, compare, require

SOURCE = "efc9907e55ab2f4550b71d1cc767c6eb3c0932dd"


def check(row, lines):
    if row["book"]:
        return None if lines in row["outcomes"] else f"Book output not released-allowed:{lines!r}"
    if row["searched"]:
        return compare({"mode":"shape","id":row["id"]},
                       {"lines":row["outcomes"][0],"legal":row["legal"]}, lines)
    return None if lines == row["outcomes"][0] else f"Nonsearch response differs:{lines!r}"


def verify(executable, reference):
    require(reference["source"] == SOURCE, "Wrong released source")
    records = reference["records"]
    require(len(records) >= 100, "Opening corpus unexpectedly narrow")
    require(any(r["id"]=="telemetry-book" and r["book"] for r in records), "Missing book telemetry")
    require(sum(r["id"].startswith("caro-") for r in records) >= 25, "Missing Caro coverage")
    failures, samples = [], 0
    engine = Engine(executable)
    try:
        require(engine.ask("setoption name Hash value 1")==[], "Hash setup rejected")
        for row in records:
            for command in ["setoption name OpeningVariety value true","setoption name OpeningCaroD5 value true",
                            "setoption name OpeningWeights value "+reference["defaultWeights"],
                            "setoption name Telemetry value false","ucinewgame"]:
                require(engine.ask(command)==[], "Reset command rejected")
            for setup in row["setup"]:
                got = engine.ask(setup["command"])
                want = setup["lines"]
                if setup["command"]=="uci":
                    got = [l for l in got if not l.startswith("id name ")]
                    want = [l for l in want if not l.startswith("id name ")]
                if got != want:
                    failures.append(dict(id=row["id"],command=setup["command"],expected=want,got=got))
            for _ in range(64 if row["book"] else 1):
                got = engine.ask(row["go"])
                samples += 1
                error = check(row,got)
                if error:
                    failures.append(dict(id=row["id"],command=row["go"],error=error))
                    break
    finally:
        engine.close()
    return dict(status="PASS" if not failures else "FAIL",source=SOURCE,cases=len(records),samples=samples,
                bookCases=sum(r["book"] for r in records),mismatches=failures,
                executableSha256=hashlib.sha256(Path(executable).read_bytes()).hexdigest())


if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--executable",required=True)
    p.add_argument("--reference",required=True)
    p.add_argument("--report",required=True)
    args=p.parse_args()
    result=verify(args.executable,json.loads(Path(args.reference).read_text(encoding="utf-8")))
    Path(args.report).write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result,indent=2))
    raise SystemExit(0 if result["status"]=="PASS" else 1)
