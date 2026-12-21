"""Independent second-pass verification; no teacher process, bounded sample memory."""
import csv,hashlib,math,random
from pathlib import Path
from label_transforms import mate_sign,raw_spec
def reference_label(row,spec):
    cap=spec["cap"]
    if spec["mode"]=="wdl":
        w,d,l=(int(row[k]) for k in ("sf_w","sf_d","sf_l"))
        p=(w+d/2)/1000
        if p<=0:return -cap
        if p>=1:return cap
        value=400*spec["scale"]*math.log(p/(1-p))
    else:
        mate=mate_sign(row)
        if mate is not None:return mate*cap
        x=int(row["raw_stockfish_cp_white"])
        if spec["mode"]=="scale":value=x*spec["scale"]
        else:
            knots=spec["knots"];a,b=knots[0],knots[1]
            if x<knots[0]["input_cp"] and spec.get("extrapolation","clamp")=="clamp":value=knots[0]["leela_cp"]
            elif x>knots[-1]["input_cp"] and spec.get("extrapolation","clamp")=="clamp":value=knots[-1]["leela_cp"]
            else:
                if x>=knots[-1]["input_cp"]:a,b=knots[-2],knots[-1]
                else:
                    for left,right in zip(knots,knots[1:]):
                        if x<=right["input_cp"]:a,b=left,right;break
                value=a["leela_cp"]+(b["leela_cp"]-a["leela_cp"])*(x-a["input_cp"])/(b["input_cp"]-a["input_cp"])
    rounded=math.floor(abs(value)+0.5)*(1 if value>=0 else -1)
    return max(-cap,min(cap,rounded))
def verify(source,out,spec,policy,total,map_file=None,seed=None,max_abs_raw=None):
    if map_file:
        fresh=raw_spec(map_file=map_file,cap=spec["cap"])
        if fresh!=spec:raise ValueError("Map changed during relabel")
        spec=fresh
    if seed is None:seed=random.SystemRandom().randrange(2**64)
    chosen=set(random.Random(seed).sample(range(total),min(1000,total)))
    checked=0
    scale=spec["scale"] if spec["mode"]=="wdl" else 1
    def chance(cp):return 1/(1+math.exp(-max(-spec["cap"],min(spec["cap"],cp))/(400*scale)))
    with (Path(source)/"scores-00.tsv").open(newline="") as a,(Path(out)/"scores-00.tsv").open(newline="") as b:
        originals=csv.DictReader(a,delimiter="\t");revised=csv.DictReader(b,delimiter="\t")
        index=0
        for old in originals:
            mate=mate_sign(old)
            if max_abs_raw is not None and (mate is not None or abs(int(old["raw_stockfish_cp_white"]))>max_abs_raw):continue
            new=next(revised,None)
            if new is None:raise ValueError("Missing filtered output row")
            index+=1
            if index-1 not in chosen:continue
            expected=reference_label(old,spec)
            delta=100*abs(chance(int(old["coach_cp_white"]))-chance(expected))
            weight=2 if policy["weight_disagreement"] and delta>policy["disagreement_wdl"] else 1
            unchanged=("fen","raw_stockfish_cp_white","coach_cp_white","result_white")
            if any(old[k]!=new[k] for k in unchanged) or int(new["stockfish_cp_white"])!=expected or int(new["weight"])!=weight or abs(float(new["disagreement_points"])-delta)>=1e-7:
                raise ValueError(f"Relabel self-check failed at source row {index}")
            checked+=1
        if next(revised,None) is not None or index!=total:raise ValueError("Filtered output row count mismatch")
    if checked!=len(chosen):raise ValueError("Relabel self-check missing selected rows")
    return dict(passed=True,checked=checked,total=total,seed=seed,
        method="random distinct kept source rows; independent second-pass label/weight recomputation",max_abs_raw=max_abs_raw,
        map_sha256=spec.get("map_sha256"),stockfish_calls=0)
