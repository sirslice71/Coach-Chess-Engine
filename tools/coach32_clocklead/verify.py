"""Synthetic clock-lead integration tests, not games or strength evidence."""
import json, subprocess
from pathlib import Path
import chess
ROOT=Path.cwd();HERE=ROOT/"tools/coach32_clocklead";OUT=ROOT/"clocklead-evidence";OUT.mkdir(exist_ok=True)
def run(args,**kw):return subprocess.run(args,check=True,**kw)
crate=ROOT/".clocklead-probe";(crate/"src").mkdir(parents=True)
(crate/"src/main.rs").write_bytes((HERE/"probe.rs").read_bytes())
(crate/"Cargo.toml").write_text('[package]\nname="clocklead-probe"\nversion="0.1.0"\nedition="2021"\n[dependencies]\ncoach-engine={path='+json.dumps(str((ROOT/"coach3").resolve()))+'}\n')
target=ROOT/".clocklead-parity-target/disabled/virtual-target"
run(["cargo","build","--release","--manifest-path",str(crate/"Cargo.toml"),"--target-dir",str(target)])
cases=[]
for line in (ROOT/"coach3/reference-inputs/coach2-search-jobs.tsv").read_text().splitlines():
    ident,fen,moves,depth=line.split("\t")
    b=chess.Board() if fen=="startpos" else chess.Board(fen)
    for move in moves.split():b.push_uci(move)
    b.fullmove_number=20
    go="go wtime 60000 btime 30000 winc 600 binc 600" if b.turn else "go wtime 30000 btime 60000 winc 600 binc 600"
    cases.append((ident,b.fen(),go))
start=chess.Board()
for full,own,other,inc in [(12,60000,30000,600),(20,4999,1000,0),(20,1000,500,600),(20,50,1,0),(20,60000,59000,600),(20,60000,0,600)]:
    start.fullmove_number=full
    cases.append((f"gate-{full}-{own}-{other}-{inc}",start.fen(),f"go wtime {own} btime {other} winc {inc} binc {inc}"))
payload="".join("\t".join([ident,fen,go,enabled,"0.01"])+"\n" for ident,fen,go in cases for enabled in ["false","true"])
done=run([str(target/"release/clocklead-probe")],input=payload,text=True,capture_output=True,timeout=600)
rows=[json.loads(l) for l in done.stdout.splitlines()]
for a,b in zip(rows[::2],rows[1::2],strict=True):
    assert a["id"]==b["id"] and a["hard"]==b["hard"] and a["soft"]==b["soft"]
    assert a["extensions"]==0
    if not b["eligible"]:
        assert b["extensions"]==0
        trim=lambda r:[l for l in r["lines"] if not l.startswith("info string clocklead")]
        assert trim(a)==trim(b),(a,b)
    elif b["hard"] is not None:
        assert b["elapsed"]<=b["hard"]+0.05,(a,b)
        assert b["finalSoft"] is None or b["finalSoft"]<=b["hard"]
active=[r for r in rows if r["on"] and r["extensions"]>0]
assert active,"No actual soft extension was exercised"
result={"cases":len(cases),"pairedRuns":len(rows),"activatedMoves":len(active),"extensionIterations":sum(r["extensions"] for r in active),
        "hardBudgetChanges":0,"noneligibleOutputDifferences":0,"maxEligibleVirtualOvershootMs":max(max(0,r["elapsed"]-r["hard"]) for r in rows if r["on"] and r["eligible"] and r["hard"] is not None),
        "samples":[r for r in active[:5]],"rows":rows}
(OUT/"clock-lead-probes.json").write_text(json.dumps(result,indent=2)+"\n")
print("CLOCKLEAD_PROBES "+json.dumps({k:v for k,v in result.items() if k!="rows"}),flush=True)
