"""Fit-only probability-space calibration. Does not relabel data or train."""
import argparse,csv,hashlib,io,json,math,statistics
from pathlib import Path
from label_transforms import raw_spec,map_value
from scale_statistics import monotone_knots,leela_chance,FORMULA,FORMULA_URL

def sigmoid(cp):
    x=max(-700,min(700,cp/400))
    return 1/(1+math.exp(-x))
def logit(p):
    p=max(.0005,min(.9995,p))
    return 400*math.log(p/(1-p))
def fit_curve(train):
    # Exactly the v1 17 bins of distinct raw-cp values (ties intact). PAVA is
    # weighted in probability space before taking logit, not after.
    bins=monotone_knots([(x,sigmoid(y)) for x,y in train])
    if len(bins)!=17:raise ValueError("Expected 17 populated raw-cp bins")
    curve=[dict(input_cp=k["new_label"],leela_cp=logit(k["leela_cp"])) for k in bins]
    negative=sorted(-k["input_cp"] for k in curve if k["input_cp"]<0)
    positive=sorted(k["input_cp"] for k in curve if k["input_cp"]>0)[-8:]
    if len(negative)!=8 or len(positive)!=8:raise ValueError("Cannot use v1's eight paired outer magnitudes")
    outer=[]
    for a,b in zip(negative,positive):
        x=(a+b)/2
        y=(map_value(x,curve)-map_value(-x,curve))/2
        outer.append(dict(input_cp=x,leela_cp=y))
    symmetric=[dict(input_cp=-k["input_cp"],leela_cp=-k["leela_cp"]) for k in reversed(outer)]+[dict(input_cp=0.,leela_cp=0.)]+outer
    return symmetric,bins
def metrics(test,knots):
    # Actual relabel semantics: linear end extrapolation, round-away, cap2500.
    errors=[];native=[]
    for x,y in test:
        raw=map_value(x,knots)
        label=max(-2500,min(2500,math.copysign(math.floor(abs(raw)+.5),raw)))
        errors.append(100*(sigmoid(label)-sigmoid(y)))
        native.append(100*(leela_chance(label)-leela_chance(y)))
    return dict(rows=len(test),sigmoid400_win_rms_pp=math.sqrt(statistics.mean(e*e for e in errors)),
        sigmoid400_mean_error_pp=statistics.mean(errors),native_Leela_Q_rms_pp=math.sqrt(statistics.mean(e*e for e in native)))
def generate(csv_path,audit_path,v1_path,out):
    audit=json.loads(Path(audit_path).read_text())
    csv_sha=hashlib.sha256(Path(csv_path).read_bytes()).hexdigest()
    with Path(csv_path).open(newline="") as h:rows=list(csv.DictReader(h))
    alias_added=csv_sha!=audit["source_csv_sha256"]
    if alias_added:
        # The prior relabel audit added an explicit alias after calculating the
        # source SHA. Prove that dropping only this identical alias restores it.
        if not rows or not all(r.get("raw_stockfish_cp_white")==r.get("raw_sf_white_cp") for r in rows):
            raise ValueError("CSV/audit SHA mismatch")
        text=io.StringIO(newline="")
        writer=csv.DictWriter(text,[k for k in rows[0] if k!="raw_stockfish_cp_white"],extrasaction="ignore",lineterminator="\r\n")
        writer.writeheader();writer.writerows(rows)
        if hashlib.sha256(text.getvalue().encode()).hexdigest()!=audit["source_csv_sha256"]:raise ValueError("CSV/audit SHA mismatch after proven alias removal")
    held=set(audit["raw_cp_fits"]["held_chunks"])
    train=[];test=[]
    for row in rows:
        if not row["schema3_label_white"] or row.get("sf_mate_white"):continue
        pair=(float(row["raw_stockfish_cp_white"]),float(row["leela_white_cp"]))
        (test if row["chunk_index"] in held else train).append(pair)
    if (len(train),len(test))!=(1587,412):raise ValueError("Frozen fit/holdout counts changed")
    knots,bins=fit_curve(train)
    # Serialize then reparse: report numbers for the published precision.
    body="# ODbL-1.0; fit on 1587 rows only, 412 whole-chunk holdout; no automatic selection.\nraw_cp\tlabel\n"
    body+="".join(f'{k["input_cp"]:.12f}\t{k["leela_cp"]:.12f}\n' for k in knots)
    out=Path(out);out.mkdir(parents=True,exist_ok=False)
    map_path=out/"leela-raw-cp-v2.tsv";map_path.write_text(body,encoding="utf-8",newline="\n")
    exact=raw_spec(map_file=map_path)["knots"]
    v1=raw_spec(map_file=v1_path)
    result=dict(schema=1,map=map_path.name,license="ODbL-1.0",
        auditCommit=audit["analysis_code_commit"],teacherCommit=audit["teacher_code_commit"],
        csvSha256=csv_sha,originalCsvSha256=audit["source_csv_sha256"],identicalRawAliasAdded=alias_added,auditSha256=hashlib.sha256(Path(audit_path).read_bytes()).hexdigest(),
        binpack="test80-2024-01-jan-2tb7p.min-v2.v6.binpack",
        binpackSha256ProvidedBySir="8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3",
        samples=2000,nonMate=1999,fitRows=1587,heldOutRows=412,heldChunks=sorted(held),
        method="v1's 17 distinct-x bins with tied raw values intact; weighted PAVA on mean sigmoid(Leela cp/400); logit with p clipped [0.0005,0.9995]; v1 odd symmetrization of eight paired outer magnitudes",
        probabilityTarget="p=sigmoid(leela_cp/400) as explicitly requested; NOT producer-native Leela Q",
        LeelaInverseFormula=FORMULA,formulaSource=FORMULA_URL,
        nativeMetric="Secondary continuity metric only: invert producer NNUE cp-to-Q formula. Exact converter revision not stored in binpack.",
        v1=metrics(test,v1["knots"]),v2=metrics(test,exact),
        mapHashConvention="UTF-8 LF; v1 input normalized for CRLF checkouts",v1Sha256=hashlib.sha256((Path(v1_path).read_text().rstrip()+"\n").encode()).hexdigest(),
        v2Sha256=hashlib.sha256(map_path.read_bytes()).hexdigest(),
        mapDefaultChanged=False,training="HOLD",stockfishCalls=0,
        publication="Authorized map/provenance only; source CSV/FENs not included")
    (out/"leela-raw-cp-v2.provenance.json").write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result,indent=2))
    return result
if __name__=="__main__":
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument("--csv",required=True,type=Path);a.add_argument("--audit",required=True,type=Path)
    a.add_argument("--v1-map",required=True,type=Path);a.add_argument("--out",required=True,type=Path)
    x=a.parse_args();generate(x.csv,x.audit,x.v1_map,x.out)
