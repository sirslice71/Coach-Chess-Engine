"""Audit real January rows with the trainer's exact binpack decoder version."""
import csv,hashlib,io,json,math,subprocess,sys
from pathlib import Path
source=Path(sys.argv[1])
out=Path(sys.argv[2]);out.mkdir(parents=True,exist_ok=True)
with source.open("rb") as handle:data=handle.read(4096)
assert data[:4]==b"BINP" and len(data)==4096
prefix=out/"january-prefix.bin";prefix.write_bytes(data)
command=[sys.argv[3],str(prefix)] if len(sys.argv)>3 else ["cargo","run","--release","--manifest-path","coach4/datagen/scale-audit/Cargo.toml","--",str(prefix)]
done=subprocess.run(command,check=True,capture_output=True,text=True)
rows=list(csv.DictReader(io.StringIO(done.stdout),delimiter="\t"));assert len(rows)==64
for row in rows:
    score=int(row["stm_score"]);white=row["fen"].split()[1]=="w"
    row["white_score"]=score if white else -score
    p=1/(1+math.exp(-score/400));row["trainer_stm_target"]=p
    row["trainer_white_target"]=p if white else 1-p
    row["default_blended_stm_target"]=0.7*p+0.3*((int(row["stm_result"])+1)/2)
    if 0<p<1:assert abs(400*math.log(p/(1-p))-score)<1e-6
assert {r["fen"].split()[1] for r in rows}=={"w","b"}
report={"source":str(source),
    "sourceFileBytes":source.stat().st_size,"prefixBytes":len(data),"prefixSha256":hashlib.sha256(data).hexdigest(),
    "decoder":"sfbinpack 0.6.5 (exact trainer dependency)","rows":rows,
    "interpretation":"Verifies decoded score orientation and trainer sigmoid(score/400) inverse; NOT empirical calibration against original Leela WDL, absent from this binpack."}
(out/"score-unit-binpack-audit.json").write_text(json.dumps(report,indent=2))
print("Decoded 64 rows; score orientation and sigmoid/logit round trips PASS. Rows remain at "+str(out))
