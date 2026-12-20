"""Local-only spread-sampled Leela vs SF19 scale audit. Never uploads data."""
import argparse,os,csv,hashlib,io,json,math,statistics,subprocess,sys,time,threading
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import chess,chess.engine
CAP=1000
def logit_cp(w,d,l):
    if min(w,d,l)<0 or w+d+l!=1000:raise ValueError("Invalid SF WDL")
    p=(w+d/2)/1000
    raw=None if p in (0,1) else 400*math.log(p/(1-p))
    label=1000 if p==1 else -1000 if p==0 else max(-1000,min(1000,round_away(raw)))
    return label,raw,p
def round_away(x):return math.floor(x+0.5) if x>=0 else math.ceil(x-0.5)
def fit(pairs):
    if len(pairs)<2:return {"n":len(pairs)}
    xs,ys=zip(*pairs);mx=statistics.mean(xs);my=statistics.mean(ys)
    xx=sum(x*x for x in xs);var=sum((x-mx)**2 for x in xs)
    slope=sum((x-mx)*(y-my) for x,y in pairs)/var if var else None
    intercept=my-slope*mx if slope is not None else None
    return {"n":len(pairs),"slope_through_zero":sum(x*y for x,y in pairs)/xx if xx else None,
            "slope":slope,"intercept":intercept,
            "rmse":math.sqrt(statistics.mean((y-(slope*x+intercept))**2 for x,y in pairs)) if slope is not None else None}
def summarize(rows):
    valid=[r for r in rows if r["schema3_label_white"] is not None]
    all_pairs=[(r["schema3_label_white"],r["leela_white_cp"]) for r in valid]
    central=[p for p in all_pairs if abs(p[1])<=1000 and abs(p[0])<1000]
    buckets={}
    for lo,hi in [(0,100),(100,300),(300,600),(600,1000)]:
        members=[r for r in valid if (lo<abs(r["leela_white_cp"])<=hi or lo==0 and r["leela_white_cp"]==0)]
        ratios=[r["leela_white_cp"]/r["schema3_label_white"] for r in members if r["schema3_label_white"]!=0]
        buckets[f"{lo}-{hi}"]={"n":len(members),"nonzero_denominator":len(ratios),"zero_denominator":len(members)-len(ratios),
            "median_Leela_over_new":statistics.median(ratios) if ratios else None,
            "opposite_sign":sum(r["leela_white_cp"]*r["schema3_label_white"]<0 for r in members)}
    central_fit=fit(central);factor=central_fit.get("slope_through_zero")
    return {"positions":len(rows),"sf_nonmate_positions":len(valid),"sf_mates_excluded":len(rows)-len(valid),
        "fit_direction":"x = schema3 label; y = Leela score; multiplier converts new labels toward Leela",
        "all_capped_fit":fit(all_pairs),"central_unsaturated_fit":central_fit,"ratio_buckets":buckets,
        "share_Leela_abs_gt_1000":sum(abs(r["leela_white_cp"])>1000 for r in rows)/max(1,len(rows)),
        "share_new_uncapped_abs_gt_1000":sum(r["new_logit_white"] is None or abs(r["new_logit_white"])>1000 for r in valid)/max(1,len(valid)),
        "share_new_at_cap":sum(abs(r["schema3_label_white"])==1000 for r in valid)/max(1,len(valid)),
        "suggested_label_scale":factor if factor is not None and factor>0 else None,
        "approximately_one":factor is not None and 0.9<=factor<=1.1,
        "suggestion_policy":"Central unsaturated through-zero fit, no sign-based exclusions; approximately one means 0.9..1.1. A suggested factor is diagnostic, not an automatic default change."}
def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--leela-scale-audit",type=Path,required=True)
    ap.add_argument("--positions",type=int,default=2000)
    ap.add_argument("--stockfish",type=Path)
    ap.add_argument("--sf-nodes",type=int,default=50000)
    ap.add_argument("--audit-workers",type=int,default=4)
    ap.add_argument("--audit-out",type=Path)
    ap.add_argument("--decoder",type=Path)
    ap.add_argument("--fixture",action="store_true",help=argparse.SUPPRESS)
    a=ap.parse_args()
    if a.positions<1 or a.sf_nodes<1 or not 1<=a.audit_workers<=18:ap.error("positive positions/nodes; 1..18 workers")
    root=Path(__file__).resolve().parents[2]
    source=a.leela_scale_audit.resolve()
    output=a.audit_out or source.parent/"leela-scale-audit"/time.strftime("%Y%m%d-%H%M%S")
    output.mkdir(parents=True,exist_ok=False)
    if a.stockfish is None:
        found=list((source.parent/"stockfish-19").rglob("*stockfish*.exe"))
        if len(found)!=1:raise ValueError("Supply --stockfish: no unique SF19 executable in data cache")
        a.stockfish=found[0]
    teacher=a.stockfish.resolve();teacher_sha=hashlib.sha256(teacher.read_bytes()).hexdigest()
    audit_root=root/"coach4/datagen/scale-audit"
    target=Path(os.environ.get("CARGO_TARGET_DIR",str(audit_root/"target")))
    if not target.is_absolute():target=audit_root/target
    decoder=a.decoder or target/"release"/("coach-datagen-scale-audit.exe" if sys.platform=="win32" else "coach-datagen-scale-audit")
    if not decoder.is_file():
        subprocess.run(["cargo","build","--release","--locked","--manifest-path",str(audit_root/"Cargo.toml")],check=True,cwd=audit_root)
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
            engine=chess.engine.SimpleEngine.popen_uci(str(teacher))
            name=engine.id.get("name","")
            if name!="Stockfish 19" and not name.startswith("Stockfish 19 "):
                engine.quit();raise ValueError("Teacher must identify Stockfish 19")
            try:engine.configure({"Threads":1,"Hash":16,"UCI_ShowWDL":True})
            except Exception:
                engine.quit();raise
            local.engine=engine
            with lock:engines.append(engine);names.append(name)
        board=chess.Board(row["fen"])
        if not board.is_valid() or board.is_check():raise ValueError("Invalid/nonquiet sample")
        local.engine.configure({"Clear Hash":None})
        info=local.engine.analyse(board,chess.engine.Limit(nodes=a.sf_nodes),game=object())
        raw=info["score"].white().score();wdl=info.get("wdl")
        leela=int(row["stm_score"])*(1 if board.turn else -1)
        if raw is None:label=logit=p=None;w=d=l=None
        else:
            if wdl is None:raise ValueError("SF19 missing WDL")
            v=wdl.white();w,d,l=v.wins,v.draws,v.losses;label,logit,p=logit_cp(w,d,l)
        return dict(index=index,fen=row["fen"],leela_white_cp=leela,
            schema3_label_white=label,new_logit_white=logit,sf_expected_white=p,
            raw_sf_white_cp=raw,sf_w=w,sf_d=d,sf_l=l,
            sf_nodes=info.get("nodes"),sf_depth=info.get("depth"),
            chunk_index=row.get("chunk_index","fixture"),chunk_offset=row.get("chunk_offset",0),
            entry_index=row.get("entry_index",index))
    rows=[]
    try:
        with ThreadPoolExecutor(max_workers=a.audit_workers) as pool:
            for row in pool.map(query,enumerate(candidates)):
                rows.append(row)
                if len(rows)%50==0:print(f"AUDIT_PROGRESS {len(rows)}/{len(candidates)} elapsed={time.perf_counter()-start:.1f}s",flush=True)
    finally:
        for engine in engines:
            try:engine.quit()
            except Exception:pass
    csv_path=output/"leela-scale-audit.csv"
    with csv_path.open("w",newline="") as handle:
        writer=csv.DictWriter(handle,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
    report=summarize(rows)
    report.update(source=str(source),source_bytes=source.stat().st_size,teacher=str(teacher),
        stockfish_name=sorted(set(names)),stockfish_sha256=teacher_sha,teacher_nodes=a.sf_nodes,
        sf_threads_each=1,hash_mb_each=16,workers=a.audit_workers,seconds=time.perf_counter()-start,
        csv=str(csv_path),private_data_notice="Keep CSV/local positions out of Git; only the separately authorized 4 KB/64-row fixture may be committed.")
    (output/"audit.json").write_text(json.dumps(report,indent=2))
    (output/"COMPLETE").write_text("Audit complete; not a training dataset.\n")
    print(json.dumps(report,indent=2),flush=True)
    print(f"SUGGESTED_LABEL_SCALE={report['suggested_label_scale']}; approximately_one={report['approximately_one']}",flush=True)
if __name__=="__main__":main()
