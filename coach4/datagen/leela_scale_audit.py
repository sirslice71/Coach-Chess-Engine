"""Local-only Leela scale audit; Rust production teacher labels, never uploads."""
import argparse,csv,hashlib,io,json,os,subprocess,sys,threading,time
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from scale_statistics import fit,summarize,text_report,leela_chance,label_chance
CAP=1000
def logit_cp(w,d,l):
    # Math-test helper only; live labels/conversion come from Rust datagen.
    import math
    if min(w,d,l)<0 or w+d+l!=1000:raise ValueError("Invalid SF WDL")
    p=(w+d/2)/1000
    raw=None if p in (0,1) else 400*math.log(p/(1-p))
    label=1000 if p==1 else -1000 if p==0 else max(-1000,min(1000,round_away(raw)))
    return label,raw,p
def round_away(x):
    import math
    return math.floor(x+0.5) if x>=0 else math.ceil(x-0.5)
def repository():
    for parent in Path(__file__).resolve().parents:
        if (parent/"coach3/Cargo.toml").is_file():return parent
    return None
def resolve_tool(name, explicit=None):
    if explicit:
        result=Path(explicit).resolve()
        if not result.is_file():raise ValueError(f"Tool missing: {result}")
        return result
    beside=Path(__file__).resolve().parent/name
    if beside.is_file():return beside
    root=repository()
    if root is None:raise ValueError(f"Package missing {name}; extract all audit tools beside this script")
    decoder=name.startswith("coach-datagen-scale-audit")
    manifest=(root/"coach4/datagen/scale-audit" if decoder else root/"coach3")
    target=Path(os.environ.get("CARGO_TARGET_DIR",str(manifest/"target")))
    if not target.is_absolute():target=manifest/target
    result=target/"release"/name
    if not result.is_file():
        command=["cargo","build","--release","--locked"]
        if not decoder:command+=["--features","coach4-datagen","--bin","coach4-datagen"]
        subprocess.run(command,check=True,cwd=manifest)
    if not result.is_file():raise ValueError(f"Build did not produce {result}")
    return result
class RustTeacher:
    def __init__(self, datagen, teacher, nodes):
        env=os.environ.copy();env.pop("COACH_DATAGEN_ARGS",None)
        self.process=subprocess.Popen([str(datagen),"--audit-teacher",str(teacher),str(nodes)],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1,env=env)
        try:
            ready=json.loads(self.process.stdout.readline())
            if not ready.get("ready") or not ready["name"].startswith("Stockfish 19"):
                raise ValueError("Rust teacher handshake failed")
            self.name=ready["name"]
        except BaseException:
            self.close();raise
    def label(self,fen):
        self.process.stdin.write(json.dumps(fen)+"\n");self.process.stdin.flush()
        line=self.process.stdout.readline()
        if not line:raise ValueError("Rust datagen teacher exited; see stderr")
        return json.loads(line)
    def close(self):
        if self.process.stdin and not self.process.stdin.closed:self.process.stdin.close()
        try:self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:self.process.kill();self.process.wait()
        if self.process.stdout:self.process.stdout.close()
def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--leela-scale-audit",type=Path,required=True)
    ap.add_argument("--positions",type=int,default=2000)
    ap.add_argument("--stockfish",type=Path)
    ap.add_argument("--sf-nodes",type=int,default=50000)
    ap.add_argument("--audit-workers",type=int,default=4)
    ap.add_argument("--audit-out",type=Path)
    ap.add_argument("--decoder",type=Path)
    ap.add_argument("--datagen",type=Path)
    ap.add_argument("--fixture",action="store_true",help=argparse.SUPPRESS)
    a=ap.parse_args()
    if a.positions<1 or a.sf_nodes<1 or not 1<=a.audit_workers<=18:ap.error("positive positions/nodes; 1..18 workers")
    source=a.leela_scale_audit.resolve()
    output=(a.audit_out or source.parent/"leela-scale-audit"/time.strftime("%Y%m%d-%H%M%S")).resolve()
    if a.stockfish is None:
        found=list((source.parent/"stockfish-19").rglob("*stockfish*.exe"))
        if len(found)!=1:raise ValueError("Supply --stockfish: no unique SF19 executable in data cache")
        a.stockfish=found[0]
    teacher=a.stockfish.resolve();teacher_sha=hashlib.sha256(teacher.read_bytes()).hexdigest()
    suffix=".exe" if sys.platform=="win32" else ""
    decoder=resolve_tool("coach-datagen-scale-audit"+suffix,a.decoder)
    datagen=resolve_tool("coach4-datagen"+suffix,a.datagen or os.environ.get("COACH_AUDIT_DATAGEN"))
    output.mkdir(parents=True,exist_ok=False)
    start=time.perf_counter()
    command=[str(decoder),str(source)] if a.fixture else [str(decoder),str(source),"--spread",str(a.positions)]
    sampled=subprocess.run(command,check=True,capture_output=True,text=True)
    candidates=list(csv.DictReader(io.StringIO(sampled.stdout),delimiter="\t"))
    if a.fixture:candidates=[r for r in candidates if r.get("quiet")=="true"]
    candidates=candidates[:a.positions]
    if len(candidates)!=a.positions:raise ValueError("Sampler returned wrong position count")
    (output/"sampler.log").write_text(sampled.stderr)
    local=threading.local();engines=[];lock=threading.Lock();names=[]
    def query(item):
        index,row=item
        if not hasattr(local,"engine"):
            engine=RustTeacher(datagen,teacher,a.sf_nodes)
            local.engine=engine
            with lock:engines.append(engine);names.append(engine.name)
        result=local.engine.label(row["fen"])
        leela=int(row["stm_score"])*(1 if row["fen"].split()[1]=="w" else -1)
        return dict(index=index,fen=row["fen"],leela_white_cp=leela,**result,
            raw_stockfish_cp_white=result["raw_sf_white_cp"],
            leela_expected_white=leela_chance(leela),
            label_expected_white=None if result["schema3_label_white"] is None else label_chance(result["schema3_label_white"]),
            chunk_index=row.get("chunk_index","fixture"),chunk_offset=row.get("chunk_offset",0),
            entry_index=row.get("entry_index",index))
    rows=[]
    try:
        with ThreadPoolExecutor(max_workers=a.audit_workers) as pool:
            for row in pool.map(query,enumerate(candidates)):
                rows.append(row)
                if len(rows)%50==0:print(f"AUDIT_PROGRESS {len(rows)}/{len(candidates)} elapsed={time.perf_counter()-start:.1f}s",flush=True)
    finally:
        for engine in engines:engine.close()
    csv_path=output/"leela-scale-audit.csv"
    with csv_path.open("w",newline="") as handle:
        writer=csv.DictWriter(handle,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
    report=summarize(rows)
    report.update(source=str(source),source_bytes=source.stat().st_size,teacher=str(teacher),
        stockfish_name=sorted(set(names)),stockfish_sha256=teacher_sha,teacher_nodes=a.sf_nodes,
        sf_threads_each=1,hash_mb_each=16,workers=a.audit_workers,seconds=time.perf_counter()-start,
        label_path="datagen::uci::Teacher::label + score_units::from_wdl_scaled(1.0); bound rows skipped",
        datagen_sha256=hashlib.sha256(datagen.read_bytes()).hexdigest(),
        decoder_sha256=hashlib.sha256(decoder.read_bytes()).hexdigest(),
        csv=str(csv_path),private_data_notice="Keep CSV/local positions out of Git; only the separately authorized 4 KB/64-row fixture may be committed.")
    (output/"audit.json").write_text(json.dumps(report,indent=2))
    raw_map={"schema":1,"input":"raw_stockfish_cp_white","output":"leela_cp",
        "knots":[{"input_cp":k["new_label"],"leela_cp":k["leela_cp"]}
                 for k in report["raw_cp_fits"]["in_sample"].get("knots",[])],
        "diagnostic_only":True,"default_applied":False,
        "fit_method":"17 ordered bins, weighted PAVA, linear interpolation, endpoint clamp",
        "source_audit_sha256":hashlib.sha256((output/"audit.json").read_bytes()).hexdigest()}
    (output/"raw-cp-monotone-map.json").write_text(json.dumps(raw_map,indent=2))
    rendered=text_report(report)
    (output/"AUDIT-SUMMARY.txt").write_text(rendered)
    (output/"COMPLETE").write_text("Audit complete; not a training dataset.\n")
    print(rendered,flush=True)
    print(f"SUGGESTED_LABEL_SCALE={report['suggested_label_scale']}; approximately_one={report['approximately_one']}",flush=True)
if __name__=="__main__":main()
