"""Read-only calibration statistics; no defaults or training targets changed."""
import bisect, math, statistics
FORMULA_URL = "https://github.com/Tilps/lc0/blob/a69c7fb1f2aefce9a8f22e6fa867e466c1d3687e/src/selfplay/loop.cc#L440-L457"
FORMULA = "cp = round(660.6*Q/(1-0.9751875*Q^10)); p=(1+Q)/2"
def leela_cp(q):
    return 660.6*q/(1-0.9751875*q**10)
def leela_chance(cp):
    # Invert the producer's NNUE-export formula, not Lc0's displayed tan formula.
    sign = -1 if cp < 0 else 1
    lo, hi = 0., 1.
    for _ in range(64):
        mid = (lo+hi)/2
        if leela_cp(mid) < abs(cp): lo = mid
        else: hi = mid
    return (1+sign*(lo+hi)/2)/2
def label_chance(cp):
    return 1/(1+math.exp(-cp/400))
def fit(pairs):
    if len(pairs)<2:return {"n":len(pairs)}
    xs,ys=zip(*pairs);mx=statistics.mean(xs);my=statistics.mean(ys)
    xx=sum(x*x for x in xs);var=sum((x-mx)**2 for x in xs)
    slope=sum((x-mx)*(y-my) for x,y in pairs)/var if var else None
    intercept=my-slope*mx if slope is not None else None
    zero=sum(x*y for x,y in pairs)/xx if xx else None
    return {"n":len(pairs),"slope_through_zero":zero,"slope":slope,"intercept":intercept,
        "rmse":math.sqrt(statistics.mean((y-(slope*x+intercept))**2 for x,y in pairs)) if slope is not None else None,
        "zero_rmse":math.sqrt(statistics.mean((y-zero*x)**2 for x,y in pairs)) if zero is not None else None}
def buckets(rows, axis):
    output={}
    for lo,hi in [(0,100),(100,300),(300,600),(600,1000),(1000,float("inf"))]:
        members=[r for r in rows if lo<abs(r[axis])<=hi or lo==0 and r[axis]==0]
        ratios=[r["leela_white_cp"]/r["schema3_label_white"] for r in members if r["schema3_label_white"]!=0]
        differences=[100*(label_chance(r["schema3_label_white"])-leela_chance(r["leela_white_cp"])) for r in members]
        def mean(v):return statistics.mean(v) if v else None
        def median(v):return statistics.median(v) if v else None
        output[f"{lo}-{'inf' if math.isinf(hi) else hi}"]={
            "n":len(members),"nonzero_denominator":len(ratios),"zero_denominator":len(members)-len(ratios),
            "median_Leela_over_new":median(ratios),
            "opposite_sign":sum(r["leela_white_cp"]*r["schema3_label_white"]<0 for r in members),
            "mean_new_minus_leela_pp":mean(differences),"median_new_minus_leela_pp":median(differences),
            "mean_absolute_pp":mean([abs(x) for x in differences]),
            "median_absolute_pp":median([abs(x) for x in differences])}
    return output
def monotone_knots(pairs, count=17):
    # Group tied x values intact, then 17 groups of distinct x's. Weighted PAVA
    # fits ordered bin means; linear interpolation gives a monotone candidate.
    unique={}
    for x,y in pairs:
        total,n=unique.get(x,(0,0));unique[x]=(total+y,n+1)
    keys=sorted(unique);count=min(count,len(keys))
    if not count:return []
    groups=[]
    for i in range(count):
        part=keys[i*len(keys)//count:(i+1)*len(keys)//count]
        n=sum(unique[x][1] for x in part)
        groups.append([sum(x*unique[x][1] for x in part)/n,sum(unique[x][0] for x in part)/n,n])
    blocks=[]
    for i,(_,y,n) in enumerate(groups):
        blocks.append([i,i,n,y*n])
        while len(blocks)>1 and blocks[-2][3]/blocks[-2][2]>blocks[-1][3]/blocks[-1][2]:
            b=blocks.pop();a=blocks.pop()
            blocks.append([a[0],b[1],a[2]+b[2],a[3]+b[3]])
    values=[0]*count
    for start,end,n,total in blocks:
        for i in range(start,end+1):values[i]=total/n
    return [{"new_label":x,"leela_cp":values[i],"n":n} for i,(x,_,n) in enumerate(groups)]
def mapped(x, knots):
    keys=[k["new_label"] for k in knots]
    if x<=keys[0]:return knots[0]["leela_cp"]
    if x>=keys[-1]:return knots[-1]["leela_cp"]
    i=bisect.bisect_right(keys,x)-1;a,b=knots[i:i+2]
    t=(x-a["new_label"])/(b["new_label"]-a["new_label"])
    return a["leela_cp"]+t*(b["leela_cp"]-a["leela_cp"])
def residual(pairs, predictor):
    errors=[predictor(x)-y for x,y in pairs]
    return {"n":len(errors),"rmse":math.sqrt(statistics.mean(e*e for e in errors)) if errors else None,
            "mae":statistics.mean(abs(e) for e in errors) if errors else None}
def chance_residual(pairs, predictor):
    errors=[100*(leela_chance(predictor(x))-leela_chance(y)) for x,y in pairs]
    return {"n":len(errors),"mean_diff_pp":statistics.mean(errors) if errors else None,
            "median_diff_pp":statistics.median(errors) if errors else None,
            "mean_absolute_pp":statistics.mean(abs(e) for e in errors) if errors else None,
            "median_absolute_pp":statistics.median(abs(e) for e in errors) if errors else None,
            "rmse_pp":math.sqrt(statistics.mean(e*e for e in errors)) if errors else None}
def comparisons(train, test):
    knots=monotone_knots(train);slope=fit(train).get("slope_through_zero")
    if not knots or slope is None:return {}
    linear=fit(train)
    line=lambda x:linear["slope"]*x+linear["intercept"]
    return {"knots":knots,"single_slope":slope,"linear_fit":linear,
            "single_slope_residual":residual(test,lambda x:slope*x),
            "linear_residual":residual(test,line),
            "monotone_residual":residual(test,lambda x:mapped(x,knots)),
            "single_slope_chance_residual":chance_residual(test,lambda x:slope*x),
            "linear_chance_residual":chance_residual(test,line),
            "monotone_chance_residual":chance_residual(test,lambda x:mapped(x,knots))}
def summarize(rows):
    valid=[r for r in rows if r["schema3_label_white"] is not None]
    pairs=[(r["schema3_label_white"],r["leela_white_cp"]) for r in valid]
    central=[p for p in pairs if abs(p[1])<=1000 and abs(p[0])<1000]
    central_fit=fit(central);factor=central_fit.get("slope_through_zero")
    # Group by sampled chunk: no position-level leakage across this holdout.
    chunks=sorted({str(r.get("chunk_index","fixture")) for r in valid})
    held=set(chunks[::5]) if len(chunks)>=5 else set()
    train=[(r["schema3_label_white"],r["leela_white_cp"]) for r in valid if str(r.get("chunk_index","fixture")) not in held]
    test=[(r["schema3_label_white"],r["leela_white_cp"]) for r in valid if str(r.get("chunk_index","fixture")) in held]
    all_fit=fit(pairs)
    raw=[r for r in valid if r.get("raw_sf_white_cp") is not None]
    raw_pairs=[(r["raw_sf_white_cp"],r["leela_white_cp"]) for r in raw]
    raw_train=[(r["raw_sf_white_cp"],r["leela_white_cp"]) for r in raw if str(r.get("chunk_index","fixture")) not in held]
    raw_test=[(r["raw_sf_white_cp"],r["leela_white_cp"]) for r in raw if str(r.get("chunk_index","fixture")) in held]
    return {"positions":len(rows),"sf_nonmate_positions":len(valid),"sf_mates_excluded":len(rows)-len(valid),
        "fit_direction":"x = schema3 label; y = Leela score",
        "all_capped_fit":all_fit,"central_unsaturated_fit":central_fit,
        "ratio_buckets":buckets(valid,"leela_white_cp"),"buckets_by_abs_new":buckets(valid,"schema3_label_white"),
        "chance_space":{"units":"expected score percentage points, not decisive-only win probability",
            "Leela_inverse":FORMULA,"formula_source":FORMULA_URL,
            "provenance":"Producer's linked lc0-data-converter uses Tilps/rescore_tb NNUE export. Binpack has no converter version or original Q/WDL; inferred pipeline, not recoverable proof of this file's exact generation.",
            "new_inverse":"p=1/(1+exp(-capped_schema3_label/400)); endpoint clipping is retained",
            **buckets(valid,"schema3_label_white")["0-100"]} if not valid else {
            "units":"expected score percentage points, not decisive-only win probability",
            "Leela_inverse":FORMULA,"formula_source":FORMULA_URL,
            "provenance":"Producer-linked lc0-data-converter uses Tilps/rescore_tb NNUE export. Exact converter revision/original Q/WDL are not stored in binpack.",
            "new_inverse":"p=1/(1+exp(-capped_schema3_label/400)); retains cap distortion",
            "mean_new_minus_leela_pp":statistics.mean(100*(label_chance(x)-leela_chance(y)) for x,y in pairs),
            "median_new_minus_leela_pp":statistics.median(100*(label_chance(x)-leela_chance(y)) for x,y in pairs),
            "mean_absolute_pp":statistics.mean(100*abs(label_chance(x)-leela_chance(y)) for x,y in pairs),
            "median_absolute_pp":statistics.median(100*abs(label_chance(x)-leela_chance(y)) for x,y in pairs)},
        "raw_cp_fits":{"input":"raw_stockfish_cp_white","target":"Leela cp",
            "all_fit":fit(raw_pairs),"in_sample":comparisons(raw_pairs,raw_pairs),
            "chunk_holdout":comparisons(raw_train,raw_test) if held else {"unavailable":"Fewer than five sampled chunks"},
            "held_chunks":sorted(held),"total_chunks":len(chunks)},
        "monotone_in_sample":comparisons(pairs,pairs),
        "monotone_chunk_holdout":comparisons(train,test) if held else {"unavailable":"Fewer than five sampled chunks"},
        "share_Leela_abs_gt_1000":sum(abs(r["leela_white_cp"])>1000 for r in rows)/max(1,len(rows)),
        "share_new_uncapped_abs_gt_1000":sum(r["new_logit_white"] is None or abs(r["new_logit_white"])>1000 for r in valid)/max(1,len(valid)),
        "share_new_at_cap":sum(abs(r["schema3_label_white"])==1000 for r in valid)/max(1,len(valid)),
        "suggested_label_scale":factor if factor is not None and factor>0 else None,
        "approximately_one":factor is not None and 0.9<=factor<=1.1,
        "suggestion_policy":"Diagnostic central slope and monotone map only. Apply neither automatically; HOLD TRAINING. Clipped/rounded WDL cannot uniquely recover Leela cp."}
def text_report(report):
    lines=["LEELA SCALE AUDIT: HOLD TRAINING",
        "Fit direction: x=new label, y=Leela cp",
        "All fit: "+str(report["all_capped_fit"]),
        "Central fit: "+str(report["central_unsaturated_fit"])]
    for key in ("ratio_buckets","buckets_by_abs_new"):
        lines.append(key+": bucket n median_ratio mean_diff_pp median_diff_pp mean_abs_pp median_abs_pp")
        for bucket,r in report[key].items():
            lines.append(bucket+" "+str(r["n"])+" "+" ".join(str(r[k]) for k in
                ("median_Leela_over_new","mean_new_minus_leela_pp","median_new_minus_leela_pp","mean_absolute_pp","median_absolute_pp")))
    lines.append("Chance overall: "+str(report["chance_space"]))
    for key in ("monotone_in_sample","monotone_chunk_holdout"):
        model=report[key];lines.append(key+": "+str({k:v for k,v in model.items() if k!="knots"}))
        lines.append("new_label -> proposed_Leela_cp (n)")
        lines.extend(f'{k["new_label"]:.3f} -> {k["leela_cp"]:.3f} ({k["n"]})' for k in model.get("knots",[]))
    raw=report["raw_cp_fits"]
    lines.append("RAW STOCKFISH CP: "+str(raw["all_fit"]))
    for key in ("in_sample","chunk_holdout"):
        model=raw[key];lines.append("raw_cp_"+key+": "+str({k:v for k,v in model.items() if k!="knots"}))
        lines.append("raw_stockfish_cp_white -> proposed_Leela_cp (n)")
        lines.extend(f'{k["new_label"]:.3f} -> {k["leela_cp"]:.3f} ({k["n"]})' for k in model.get("knots",[]))
    lines.append(report["suggestion_policy"])
    return "\n".join(lines)+"\n"
