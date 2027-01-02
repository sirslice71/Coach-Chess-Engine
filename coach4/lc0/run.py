"""Sir's two explicit commands. Importing this module starts nothing."""
import argparse
import csv
import itertools
import math
from pathlib import Path
import random
import shutil
import statistics
import sys
import tempfile
import time
import subprocess
import zipfile

from teacher import ROOT, ENGINE, NET, WEIGHTS, OPTIONS, team, label
from pools import read, save, sha, sources, rows, relabel
from scale_statistics import leela_chance
from label_transforms import raw_spec, map_value, cap_value

sys.path.insert(0,str(ROOT/"loop"))
from controller import lock, Loop
from switch_confirm import journal

ARCHIVE = "8d0ce17676eb15e303bea9e790742d31c94ce5d24107f6187adc58e820f6d2f7"
ZIP = "https://github.com/LeelaChessZero/lc0/releases/download/v0.32.1/lc0-v0.32.1-windows-gpu-nvidia-cuda12.zip"
URL = "https://storage.lczero.org/files/networks-contrib/big-transformers/"+WEIGHTS
SHARED = Path("G:/coach4/coach4/pack/history-sprt.lock")
MAPS = ROOT/"datagen/maps"


def require(file, expected):
    if sha(file)!=expected:
        raise ValueError(f"SHA-256 mismatch: {file}")


def prepare(folder):
    # Only the explicit check --prepare command fetches files. Never install.
    with tempfile.TemporaryDirectory(dir=folder.parent) as tmp:
        tmp = Path(tmp)
        stage = tmp/"verified"
        stage.mkdir()
        archive = tmp/"cuda.zip"
        for url,path,expected in [(ZIP,archive,ARCHIVE),(URL,stage/WEIGHTS,NET)]:
            print("Fetching approved file",url,flush=True)
            # Windows curl's default retry set excludes some upstream 5xx
            # responses (including HTTP 525). Retry the same official URL only.
            for delay in (0, 5, 15, 45):
                time.sleep(delay)
                fetched = subprocess.run(["curl.exe","-q","--fail","--location",
                                          "--proto","=https","--connect-timeout","30",
                                          "--max-time","1800","--output",str(path),url])
                if fetched.returncode == 0:
                    break
            fetched.check_returncode()
            require(path,expected)
        with zipfile.ZipFile(archive) as z:
            for entry in z.infolist():
                name = Path(entry.filename).name
                if name=="lc0.exe" or name.lower().endswith((".dll",".txt")):
                    with z.open(entry) as src, (stage/name).open("xb") as dst:
                        shutil.copyfileobj(src,dst)
        require(stage/"lc0.exe",ENGINE)
        save(stage/"files.json",{p.name:sha(p) for p in stage.iterdir()})
        stage.rename(folder)


def holdout(data):
    provenance = read(MAPS/"leela-raw-cp-v2.provenance.json")
    allowed = {provenance["csvSha256"],provenance["originalCsvSha256"]}
    audit = data/"leela-scale-audit"
    for file in sorted(audit.rglob("leela-scale-audit.csv")):
        digest = sha(file)
        if digest not in allowed:
            continue
        with file.open(encoding="utf-8-sig",newline="") as f:
            selected = [r for r in csv.DictReader(f) if r["chunk_index"] in provenance["heldChunks"]
                        and r["schema3_label_white"] and not r.get("sf_mate_white")]
        if len(selected)!=412 or {r["chunk_index"] for r in selected}!=set(provenance["heldChunks"]):
            raise ValueError("Wrong audit holdout")
        baseline = accuracy(selected,[0.0]*len(selected))["referencePP"]
        if abs(baseline-provenance["v1"]["native_Leela_Q_rms_pp"])>1e-7:
            raise ValueError(f"Historical 4.17 reference did not reproduce: {baseline}")
        v2 = accuracy(selected,[0.0]*len(selected),2)["referencePP"]
        if abs(v2-provenance["v2"]["native_Leela_Q_rms_pp"])>1e-7:
            raise ValueError(f"Historical V2 reference did not reproduce: {v2}")
        print("Dec 20 holdout",file,digest,"reference",baseline)
        return selected,digest
    raise ValueError(f"Neither verified Dec 20 CSV found under {audit}. No binpacks will be opened.")


def accuracy(sample, values, version=1):
    knots = raw_spec(map_file=MAPS/f"leela-raw-cp-v{version}.tsv")["knots"]
    chunks = {}
    for row,q in zip(sample,values,strict=True):
        target = leela_chance(int(row["leela_white_cp"]))
        raw = int(row.get("raw_stockfish_cp_white") or row["raw_sf_white_cp"])
        ref = leela_chance(cap_value(map_value(raw,knots),2500))
        # Compare the actual rounded/capped training labels in native Q space.
        estimate = leela_chance(label(q))
        chunks.setdefault(row["chunk_index"],[]).append(((100*(estimate-target))**2,(100*(ref-target))**2))

    def rms(pairs):
        return [math.sqrt(statistics.mean(col)) for col in zip(*pairs)]
    groups = list(chunks.values())
    error,base = rms(itertools.chain.from_iterable(groups))
    # Paired bootstrap over whole held-out chunks, preserving both predictions.
    rng = random.Random(1220)
    differences = []
    for _ in range(2000):
        a,b = rms(itertools.chain.from_iterable(rng.choices(groups,k=len(groups))))
        differences.append(a-b)
    upper = sorted(differences)[1899]
    return dict(rmsPP=error,referencePP=base,upperDelta95PP=upper,clear=error<base and upper<0)


def sample_fens(pools, size=10000):
    # Read a proportionate prefix of each V2 pool. Reuse exactly the same set.
    remaining,total = size,sum(n for _,n in pools)
    if total<remaining:
        raise ValueError(f"Need {size} self-play positions")
    fens = []
    for source,n in pools:
        take = round(remaining*n/total)
        fens.extend(r[0] for r in itertools.islice(rows(source),take))
        remaining -= take
        total -= n
    if len(fens)!=size:
        raise ValueError("Short timing sample")
    return fens


def check(data,engine,net,pools):
    sample,digest = holdout(data)
    positions = sample_fens(pools)
    total = sum(n for _,n in pools)
    report = dict(lc0Sha256=ENGINE,netSha256=NET,options=OPTIONS,auditSha256=digest,
                  holdoutRows=len(sample),pools=len(pools),rows=total,timings=[])
    for workers in (1,2):
        try:
            with team([str(engine)],net,workers) as score:
                if workers==1:
                    for nodes in (1,100):
                        values = score([r["fen"] for r in sample],nodes)
                        metrics = accuracy(sample,values,2)
                        metrics["qWhite"] = values
                        report[str(nodes)] = metrics
                        print(f"{nodes} nodes: {metrics['rmsPP']:.4f} pp RMS vs V2 {metrics['referencePP']:.4f} pp, "
                              f"paired 95% upper difference {metrics['upperDelta95PP']:+.4f} pp",flush=True)
                score(positions[:workers],100)
                start = time.perf_counter()
                for i in range(0,10000,500):
                    score(positions[i:i+500],100)
                    print(f"{workers} process(es): {i+500}/10000",flush=True)
                elapsed = time.perf_counter()-start
                rate = 10000/elapsed
                hours = total/rate/3600
                report["timings"].append(dict(processes=workers,positions=10000,nodes=100,
                                              seconds=elapsed,positionsPerSecond=rate,estimatedHours=hours))
                print(f"{workers} process(es): {rate:.2f} positions/s, {total} rows ~{hours:.2f} h",flush=True)
        except (OSError,RuntimeError,ValueError) as exc:
            if workers==1:
                raise
            print("Two-process trial failed",exc)
            report["twoWorkerError"]=str(exc)
    report["workers"] = max(report["timings"],key=lambda t:t["positionsPerSecond"])["processes"]
    if not report["100"]["clear"]:
        print("Not clearly below V2. The 100-node relabel is not worth running.")
    else:
        print("Clearly below V2. Check only, stopping before full relabel.")
    save(data/"lc0-check.json",report)


def execute(args):
    data = args.data.resolve(strict=True)
    tools = data/"lc0-0.32.1-t3"
    if args.prepare and not tools.exists():
        prepare(tools)
    engine,net = tools/"lc0.exe",tools/WEIGHTS
    require(engine,ENGINE)
    require(net,NET)
    for name,value in read(tools/"files.json").items():
        require(tools/name,value)
    if (tools/"lc0.config").exists():
        raise ValueError("Unexpected lc0.config in isolated engine directory")
    pools = sources(data)
    if args.mode=="check":
        return check(data,engine,net,pools)
    import speed
    if args.mode=="speed":
        return speed.measure(data,engine,net,pools)
    if args.setting:
        return speed.full(data,engine,net,pools,args.setting)
    report = read(data/"lc0-check.json")
    if (report["lc0Sha256"]!=ENGINE or report["netSha256"]!=NET or report["options"]!=OPTIONS
            or report["holdoutRows"]!=412 or report["workers"] not in (1,2)):
        raise ValueError("Run the check for these settings first")
    speed.gate(data,report,report["100"])
    with team([str(engine)],net,report["workers"]) as score:
        for folder,n in pools:
            relabel(folder,n,data/"selfplay-lc0",engine,net,score)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode",choices=("check","full","loop","speed"))
    parser.add_argument("--data",type=Path,default=Path("G:/nnue-data"))
    parser.add_argument("--prepare",action="store_true")
    parser.add_argument("--setting",help="Exact setting ID from lc0-speed.json. Full mode only.")
    args = parser.parse_args()
    if args.setting and args.mode!="full":
        parser.error("--setting requires full mode")
    if args.prepare and args.mode!="check":
        parser.error("Only check can prepare downloads")
    if args.mode=="loop":
        state = journal(args.data/"coach4-loop")
        if state["stage"]!="label" or state["recipe"].get("labels")!="lc0":
            raise ValueError("Expected lc0 loop label stage")
        # The supervisor owns both locks and enforces idle time in this path.
        with lock(args.data/"lc0-labels.lock"):
            return execute(args)
    print("Waiting for",SHARED,"and three idle minutes. The nonstop loop holds this lock.",flush=True)
    while True:
        try:
            handle = lock(SHARED)
            break
        except PermissionError:
            time.sleep(10)
    with handle, lock(args.data/"lc0-labels.lock"):
        from types import SimpleNamespace
        idle = SimpleNamespace(args=SimpleNamespace(shell="powershell.exe"))
        print("History lock acquired. Waiting for three idle minutes.",flush=True)
        start = None
        while True:
            if Loop.busy(idle):
                start = None
            elif start is None:
                start = time.monotonic()
            elif time.monotonic()-start >= 180:
                break
            time.sleep(5)
        execute(args)


if __name__=="__main__":
    main()
