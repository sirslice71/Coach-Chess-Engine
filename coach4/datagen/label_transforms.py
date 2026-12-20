"""Explicit offline target transforms. No engine, generation or training defaults."""
import bisect,csv,hashlib,io,json,math
from pathlib import Path
WDL_UNITS="wdl-logit-400-cap-1000-v1"
RAW_UNITS="raw-sf-calibrated-to-leela-cap-v1"
def rounded(value):
    return math.floor(value+0.5) if value>=0 else math.ceil(value-0.5)
def cap_value(value,cap):
    if not math.isfinite(value):raise ValueError("Non-finite target")
    return max(-cap,min(cap,rounded(value)))
def validate_raw(spec):
    if spec.get("input")!="raw_stockfish_cp_white" or spec.get("output")!="leela_cp":
        raise ValueError("Map must explicitly transform raw_stockfish_cp_white to leela_cp")
    cap=spec.get("cap",1000)
    if type(cap) is not int or not 1<=cap<=10000:raise ValueError("Label cap must be an integer 1..10000")
    mode=spec.get("mode")
    if mode=="scale":
        scale=spec.get("scale")
        if not isinstance(scale,(float,int)) or not math.isfinite(scale) or not 0.01<=scale<=100:
            raise ValueError("Raw cp scale must be finite and within 0.01..100")
    elif mode=="monotone":
        knots=spec.get("knots",[])
        if not 2<=len(knots)<=1000:raise ValueError("Monotone map needs 2..1000 knots")
        previous=None
        for k in knots:
            x,y=k["input_cp"],k["leela_cp"]
            if not all(isinstance(v,(int,float)) and math.isfinite(v) for v in (x,y)):
                raise ValueError("Invalid map knot")
            if previous is not None and (x<=previous[0] or y<previous[1]):
                raise ValueError("Map input must increase strictly and output must be monotone")
            previous=(x,y)
    else:raise ValueError("Unknown raw label transform")
    if spec.get("extrapolation","clamp") not in ("clamp","linear"):raise ValueError("Unknown extrapolation")
    if spec.get("symmetric"):
        knots=spec["knots"]
        if not any(k["input_cp"]==0 and k["leela_cp"]==0 for k in knots):raise ValueError("Symmetric map must contain (0,0)")
        for a,b in zip(knots,reversed(knots)):
            if abs(a["input_cp"]+b["input_cp"])>1e-8 or abs(a["leela_cp"]+b["leela_cp"])>1e-8:
                raise ValueError("TSV map must be odd-symmetric")
    return spec
def raw_spec(scale=None,map_file=None,cap=2500):
    if (scale is None)==(map_file is None):raise ValueError("Choose raw cp scale OR map")
    spec={"input":"raw_stockfish_cp_white","output":"leela_cp","cap":cap,"mate_policy":"cap"}
    if scale is not None:spec.update(mode="scale",scale=scale)
    else:
        payload=Path(map_file).read_bytes()
        if Path(map_file).suffix.lower()==".tsv":
            lines=[line for line in payload.decode("utf-8-sig").splitlines() if line.strip() and not line.lstrip().startswith("#")]
            rows=list(csv.DictReader(lines,delimiter="\t"))
            if not rows or set(rows[0])!={"raw_cp","label"}:raise ValueError("TSV header must be raw_cp<TAB>label")
            data={"schema":1,"input":spec["input"],"output":spec["output"],
                "knots":[{"input_cp":float(r["raw_cp"]),"leela_cp":float(r["label"])} for r in rows],"symmetric":True}
        else:data=json.loads(payload)
        if data.get("schema")!=1 or data.get("input")!=spec["input"] or data.get("output")!=spec["output"]:
            raise ValueError("Not an explicit raw cp -> Leela calibration map")
        spec.update(mode="monotone",knots=data["knots"],map_sha256=hashlib.sha256(payload).hexdigest(),extrapolation="linear",symmetric=data.get("symmetric",False))
    return validate_raw(spec)
def specification(meta):
    if meta.get("score_units")==WDL_UNITS:
        scale=float(meta.get("policy",{}).get("label_scale",1))
        if not math.isfinite(scale) or not 0.01<=scale<=100:raise ValueError("Invalid label scale")
        return {"mode":"wdl","scale":scale,"cap":1000}
    if meta.get("score_units")==RAW_UNITS and meta.get("relabelled_training_only") is True:
        return validate_raw(meta["label_transform"])
    raise ValueError("Unsupported label units/transform")
def value(row,spec):
    if spec["mode"]=="wdl":
        w,d,l=(int(row[k]) for k in ("sf_w","sf_d","sf_l"))
        if min(w,d,l)<0 or w+d+l!=1000:raise ValueError("Invalid stored WDL")
        p=(w+d/2)/1000
        return 1000 if p==1 else -1000 if p==0 else cap_value(400*spec["scale"]*math.log(p/(1-p)),1000)
    mate=mate_sign(row)
    if mate is not None:
        if spec.get("mate_policy")=="cap":return mate*spec["cap"]
        raise ValueError("Raw source contains mate score without cap policy")
    raw=int(row["raw_stockfish_cp_white"])
    if abs(raw)>=1000:raise ValueError("Raw source contains non-mate post-cutoff score")
    target=raw*spec["scale"] if spec["mode"]=="scale" else map_value(raw,spec["knots"],spec.get("extrapolation","clamp"))
    return cap_value(target,spec["cap"])
def mate_sign(row):
    for key in ("raw_stockfish_mate_white","sf_mate_white"):
        if row.get(key) not in (None,""):
            distance=int(row[key])
            if distance:return 1 if distance>0 else -1
            return -1 if row["fen"].split()[1]=="w" else 1
    raw=row.get("raw_stockfish_cp_white")
    if raw not in (None,"") and abs(int(raw))>=20000:return 1 if int(raw)>0 else -1
    return None
def map_value(raw,knots,extrapolation="linear"):
    if raw<=knots[0]["input_cp"]:
        if extrapolation=="clamp":return knots[0]["leela_cp"]
        a,b=knots[:2]
    elif raw>=knots[-1]["input_cp"]:
        if extrapolation=="clamp":return knots[-1]["leela_cp"]
        a,b=knots[-2:]
    else:
        i=bisect.bisect_right([k["input_cp"] for k in knots],raw)-1
        a,b=knots[i:i+2]
    return a["leela_cp"]+(raw-a["input_cp"])*(b["leela_cp"]-a["leela_cp"])/(b["input_cp"]-a["input_cp"])

def chance(cp,spec):
    scale=spec["scale"] if spec["mode"]=="wdl" else 1
    return 1/(1+math.exp(-max(-spec["cap"],min(spec["cap"],cp))/(400*scale)))
