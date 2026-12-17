"""Check exact released options/errors/book output and legal search fallthrough."""
import argparse
import hashlib
import json
from pathlib import Path
from verify_coach2_uci import Engine, RefusedPositionPolicy, compare, require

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
    failures, samples, policy_rows = [], 0, []
    engine = Engine(executable)
    try:
        require(engine.ask("setoption name Hash value 1")==[], "Hash setup rejected")
        for row in records:
            for command in ["setoption name OpeningVariety value true","setoption name OpeningCaroD5 value true",
                            "setoption name OpeningWeights value "+reference["defaultWeights"],
                            "setoption name Telemetry value false","ucinewgame"]:
                require(engine.ask(command)==[], "Reset command rejected")
            # Coach3 policy (user decision 2026-12-17, see verify_coach2_uci.py):
            # a refused position is silent and the next go reports it.
            policy = RefusedPositionPolicy()
            for setup in row["setup"]:
                got = engine.ask(setup["command"])
                want = setup["lines"]
                expected = policy.expect(setup["command"], want)
                if expected is not None:
                    policy_rows.append(dict(id=row["id"],command=setup["command"],reason=expected[1],
                                            released=want,coach3=expected[0]))
                    want = expected[0]
                if setup["command"]=="uci":
                    got = [l for l in got if not l.startswith("id name ")]
                    want = [l for l in want if not l.startswith("id name ")]
                if got != want:
                    failures.append(dict(id=row["id"],command=setup["command"],expected=want,got=got))
            go_policy = policy.expect(row["go"], [])
            if go_policy is not None:
                policy_rows.append(dict(id=row["id"],command=row["go"],reason=go_policy[1],
                                        released=row["outcomes"],coach3=go_policy[0]))
            for _ in range(64 if row["book"] else 1):
                got = engine.ask(row["go"])
                samples += 1
                if go_policy is not None:
                    error = None if got == go_policy[0] else f"Policy response differs:{got!r}"
                else:
                    error = check(row,got)
                if error:
                    failures.append(dict(id=row["id"],command=row["go"],error=error))
                    break
    finally:
        engine.close()
    return dict(status="PASS" if not failures else "FAIL",source=SOURCE,cases=len(records),samples=samples,
                bookCases=sum(r["book"] for r in records),mismatches=failures,policyRows=policy_rows,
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
