"""Streaming unique-row diagnostics. All scores and ratios are White-relative."""
import bisect,collections
from label_transforms import mate_sign
EDGES=(-1000,-600,-400,-250,-150,-100,-50,-25,0,25,50,100,150,250,400,600,1000)
def bin_name(i):
    lo="-inf" if i==0 else str(EDGES[i-1]);hi="+inf" if i==len(EDGES) else str(EDGES[i])
    return f"({lo},{hi}{')' if i==len(EDGES) else ']'}"
def phase(fen):
    npm=sum({"n":3,"b":3,"r":5,"q":9}.get(p.lower(),0) for p in fen.split()[0])
    return ">=24" if npm>=24 else "12-23" if npm>=12 else "<12"
class Statistics:
    def __init__(self,cap):
        self.cap=cap;self.n=0;self.capped=0;self.twice=0;self.mates=0
        self.groups=collections.defaultdict(lambda:[0,0,0,0])
    def add(self,row,label,weight):
        mate=mate_sign(row);raw=int(row["raw_stockfish_cp_white"]) if mate is None else mate*20000
        bucket=bisect.bisect_left(EDGES,raw);stm=row["fen"].split()[1];p=phase(row["fen"])
        coach=int(row["coach_cp_white"])
        self.n+=1;self.capped+=abs(label)==self.cap;self.twice+=weight==2;self.mates+=mate is not None
        for key in (("all","all",bucket),(p,"all",bucket),("all",stm,bucket),(p,stm,bucket)):
            v=self.groups[key];v[0]+=1;v[1]+=label;v[2]+=coach;v[3]+=abs(label)
    def report(self):
        rows=[]
        combinations=[("all","all")]+[(p,s) for p in (">=24","12-23","<12") for s in ("all","w","b")]+[("all","w"),("all","b")]
        for p,stm in combinations:
            for i in range(len(EDGES)+1):
                n,label,coach,absolute=self.groups[(p,stm,i)]
                rows.append(dict(phase=p,side_to_move=stm,raw_cp_bin=bin_name(i),rows=n,
                    mean_label=label/n if n else None,mean_coach_cp_white=coach/n if n else None,
                    mean_abs_label=absolute/n if n else None,
                    mean_label_minus_mean_coach=(label-coach)/n if n else None,
                    mean_coach_over_mean_label=coach/label if n and label else None))
        return dict(rows=self.n,share_at_cap=self.capped/max(1,self.n),
            share_weight_2=self.twice/max(1,self.n),mate_rows=self.mates,label_cap=self.cap,
            material_definition="Total both-colour N=3 B=3 R=5 Q=9; pawn/king=0",
            ratio_definition="mean(coach_cp_white)/mean(label), NOT mean(row ratios); zero denominator => N/A",
            score_orientation="White-relative for BOTH sides to move; no extra sign flip",
            raw_cp_edges=list(EDGES),breakdowns=rows)
def render(report):
    def number(x):return "N/A" if x is None else f"{x:.6f}"
    lines=[f"Rows: {report['rows']}",f"Share at cap {report['label_cap']}: {report['share_at_cap']:.6%}",
        f"Share with weight 2: {report['share_weight_2']:.6%}",f"Mate rows capped directly: {report['mate_rows']}",
        report["material_definition"],report["ratio_definition"],report["score_orientation"],
        "phase stm raw_cp_bin rows mean_abs_label mean_label mean_coach_cp_white label_minus_coach coach_over_label"]
    lines.extend(" ".join([r["phase"],r["side_to_move"],r["raw_cp_bin"],str(r["rows"])]+
        [number(r[k]) for k in ("mean_abs_label","mean_label","mean_coach_cp_white",
          "mean_label_minus_mean_coach","mean_coach_over_mean_label")]) for r in report["breakdowns"])
    return "\n".join(lines)+"\n"
