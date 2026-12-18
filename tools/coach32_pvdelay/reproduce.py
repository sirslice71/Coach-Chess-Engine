"""Reproduce hist-g11_9 before selecting any candidate. No games."""
import json, subprocess, time, shutil
from pathlib import Path
import chess
ROOT=Path.cwd()
OUT=ROOT/"pvdelay-output"
OUT.mkdir(exist_ok=True)
SRC=ROOT/"coach3"
rows=[line.split("\t") for line in (SRC/"reference-inputs/coach2-search-jobs.tsv").read_text().splitlines()]
target=next(r for r in rows if r[0]=="hist-g11_9")
board=chess.Board()
for move in target[2].split(): board.push_uci(move)
print("TARGET_FEN "+board.fen(),flush=True)
def run(args,**kw): return subprocess.run(args,check=True,**kw)
variants={"off":"coach2-search,coach3-king-safety","pawn":"coach3-corrhist,coach3-king-safety","g2":"corrhist-mateguard-medium,coach3-king-safety"}
result={"fen":board.fen(),"rows":[]}
for label,features in variants.items():
    dest=ROOT/(".pvbuild-"+label)
    run(["cargo","build","--release","--locked","--no-default-features","--features",features,
         "--bin","coach2-search-lab","--target-dir",str(dest)],cwd=SRC)
    exe=dest/"release/coach2-search-lab"
    for depth in range(1,14):
        data="\t".join([target[0],target[1],target[2],str(depth)])+"\n"
        t=time.perf_counter()
        done=run([str(exe)],input=data,text=True,capture_output=True,timeout=300)
        row=json.loads(done.stdout);row.pop("root")
        replay=board.copy()
        for m in row["pv"]: replay.push_uci(m)
        item={"variant":label,"requestedDepth":depth,"seconds":time.perf_counter()-t,
              "pvCheckmate":replay.is_checkmate(),**row}
        result["rows"].append(item)
        print("PVDELAY_ROW "+json.dumps(item),flush=True)
        (OUT/"reproduction.json").write_text(json.dumps(result,indent=2)+"\n")
# Diagnostic-only copied engine: aggregate raw/material/correction triples actually gated.
copy=ROOT/".trace-crate"
shutil.copytree(SRC,copy,ignore=shutil.ignore_patterns("target"))
p=copy/"src/coach2_search/search.rs"
text=p.read_text()
needle='            if !super::corrhist::correction_allowed(self.pos.board(), raw) {'
trace="""            if self.se_root_depth >= 10 {
                let b = self.pos.board();
                let np: i32 = [(cozy_chess::Piece::Knight,300),(cozy_chess::Piece::Bishop,310),(cozy_chess::Piece::Rook,500),(cozy_chess::Piece::Queen,900)]
                    .into_iter().map(|(p,v)| b.pieces(p).len() as i32*v).sum();
                let correction = self.corrhist.correction(b);
                if correction != 0 {
                    TRACE.with(|cell| {
                        let mut map=cell.borrow_mut();
                        *map.entry((self.se_root_depth,raw/100,np,correction,super::corrhist::correction_allowed(b,raw))).or_insert(0_u64)+=1;
                    });
                }
            }
"""
# Emit a histogram once at process exit through an explicit lab hook.
text=text.replace(needle,trace+needle)
text+='''\nthread_local! {
static TRACE: std::cell::RefCell<std::collections::BTreeMap<(i32,i32,i32,i32,bool),u64>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}
pub fn print_guard_trace() {
    TRACE.with(|c| for (key,count) in c.borrow().iter() { eprintln!("GUARD_TRACE {:?} {}",key,count); });
}
'''
p.write_text(text)
p=copy/"src/bin/coach2-search-lab.rs"
text=p.read_text().replace('        .expect("stdout");\n    }\n}', '        .expect("stdout");\n        coach_engine::coach2_search::search::print_guard_trace();\n    }\n}')
p.write_text(text)
dest=ROOT/".pvbuild-trace"
run(["cargo","build","--release","--locked","--no-default-features","--features",variants["g2"],"--bin","coach2-search-lab","--target-dir",str(dest)],cwd=copy)
data="\t".join([target[0],target[1],target[2],"11"])+"\n"
done=run([str(dest/"release/coach2-search-lab")],input=data,text=True,capture_output=True,timeout=300)
(OUT/"hist-d11-trace.txt").write_text(done.stderr)
(OUT/"hist-d11-traced-row.json").write_text(done.stdout)
original=next(r for r in result["rows"] if r["variant"]=="g2" and r["requestedDepth"]==11)
assert {k:v for k,v in json.loads(done.stdout).items() if k!="root"}=={k:v for k,v in original.items() if k not in ["variant","requestedDepth","seconds","pvCheckmate"]}
print("TRACE_SUMMARY "+json.dumps({"lines":len(done.stderr.splitlines()),"nodeOutputUnchanged":True}),flush=True)
# Compact histogram for inference, full precision triples retained as artifact.
import re
hist={}
for line in done.stderr.splitlines():
    m=re.fullmatch(r"GUARD_TRACE \((\d+), (-?\d+), (\d+), (-?\d+), (true|false)\) (\d+)",line)
    if m:
        key=(int(m[1]),int(m[3]),m[5])
        hist[key]=hist.get(key,0)+int(m[6])
print("TRACE_MATERIAL "+json.dumps([{"depth":d,"nonPawnCp":np,"allowed":allow,"count":n} for (d,np,allow),n in hist.items()]),flush=True)
