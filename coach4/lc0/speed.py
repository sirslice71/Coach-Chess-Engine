"""Single-process lc0 timing and paired accuracy. Never launches full mode."""
import re
import time
from teacher import ENGINE, NET, OPTIONS, team
from uci_probe import probe
from pools import checksum, read, save, relabel
from run import accuracy, sample_fens, holdout

BATCHES = (8, 16, 32, 64)
CURRENT = ("cuda-fp16", 8, 100)


def backends(engine):
    header = probe(engine, "header", timeout=60)
    if "id name Lc0 v0.32.1" not in header.splitlines() or "uciok" not in header.splitlines():
        raise ValueError("Unexpected lc0 handshake")
    option = next(line for line in header.splitlines() if line.startswith("option name Backend type combo "))
    choices = list(dict.fromkeys(re.findall(r"\bvar ((?:cuda|cudnn)[a-z0-9-]*)\b", option)))
    if CURRENT[0] not in choices:
        raise ValueError(f"Expected cuda-fp16. Got {option}")
    print("Advertised CUDA backends:", *choices)
    return choices


def setting(backend, batch, nodes):
    return dict(id=f"{backend}-b{batch}-n{nodes}",backend=backend,batch=batch,nodes=nodes)


def gate(data, report, result):
    sample, digest = holdout(data)
    values = result.get("qWhite", [])
    if (report.get("auditSha256") != digest or len(sample) != 412 or len(values) != 412
            or report.get("lc0Sha256") != ENGINE or report.get("netSha256") != NET
            or report.get("options") != OPTIONS):
        raise ValueError("Missing paired V2 evidence for these settings. Repeat the check.")
    metric = accuracy(sample, values, 2)
    if not metric["clear"]:
        raise ValueError("No clear paired improvement over V2. Full relabel refused.")


def test_setting(engine, net, positions, sample, spec):
    nodes = spec["nodes"]
    print("Starting", spec["id"], flush=True)
    with team([str(engine)],net,1,spec["backend"],spec["batch"]) as score:
        values = score([row["fen"] for row in sample], nodes)
        start = time.perf_counter()
        score(positions,nodes)
        elapsed = time.perf_counter()-start
    metrics = accuracy(sample,values,2)
    return dict(**spec, **metrics, seconds=elapsed, positionsPerSecond=len(positions)/elapsed,
                qWhite=values, evidence=checksum([spec,values]))


def measure(data, engine, net, pools):
    choices = backends(engine)
    sample, digest = holdout(data)
    positions = sample_fens(pools,2000)
    report = dict(auditSha256=digest,holdoutRows=len(sample),positions=len(positions),
                  sampleSha256=checksum(positions),lc0Sha256=ENGINE,netSha256=NET,options=OPTIONS,
                  processes=1,currentPP=2.6545,backends=choices,results=[],complete=False)
    path = data/"lc0-speed.json"
    results = report["results"]

    def attempt(spec):
        try:
            row = test_setting(engine,net,positions,sample,spec)
            print(f"{row['id']} {row['positionsPerSecond']:.2f} positions/s, RMS {row['rmsPP']:.4f} pp "
                  f"(current 2.6545, V2 {row['referencePP']:.4f}), paired 95% upper vs V2 "
                  f"{row['upperDelta95PP']:+.4f} pp, clear={row['clear']}",flush=True)
        except (OSError,RuntimeError,ValueError,MemoryError) as exc:
            row = dict(**spec,error=str(exc) or type(exc).__name__)
            print(spec["id"],"failed, continuing with a fresh process:",row["error"],flush=True)
        results.append(row)
        save(path,report)

    for backend in choices:
        for batch in BATCHES:
            attempt(setting(backend,batch,100))
    fastest = sorted((r for r in results if "error" not in r),
                     key=lambda r:-r["positionsPerSecond"])[:2]
    if not fastest:
        raise RuntimeError("All 100-node settings failed. Inspect lc0-speed.json")
    for row in fastest:
        for nodes in (25,50):
            attempt(setting(row["backend"],row["batch"],nodes))
    report["complete"] = True
    save(path,report)
    print("Speed check only. No labels written.", path)


def full(data, engine, net, pools, requested):
    report = read(data/"lc0-speed.json")
    matches = [r for r in report["results"] if r["id"]==requested and "error" not in r]
    if not report["complete"] or len(matches)!=1:
        raise ValueError("No completed speed result for this setting")
    row = matches[0]
    backend,batch,nodes = row["backend"],row["batch"],row["nodes"]
    spec = setting(backend,batch,nodes)
    if (backend not in backends(engine) or batch not in BATCHES or nodes not in (25,50,100)
            or spec["id"] != requested or row["evidence"] != checksum([spec,row["qWhite"]])):
        raise ValueError("Changed setting or paired evidence")
    gate(data, report, row)
    original = (backend,batch,nodes) == CURRENT
    root = data/("selfplay-lc0" if original else "selfplay-lc0-"+requested)
    with team([str(engine)],net,1,backend,batch) as score:
        for source,n in pools:
            relabel(source,n,root,engine,net,score,None if original else spec)
