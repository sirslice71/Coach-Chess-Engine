"""Audit real January rows with the trainer's exact binpack decoder version."""
import base64,csv,hashlib,io,json,math,subprocess,sys
from pathlib import Path
fixture=Path("coach4/datagen/test-fixtures/leela-january")
is_fixture=sys.argv[1]=="--fixture"
source=Path("test80-2024-01-jan-2tb7p.min-v2.v6.binpack") if is_fixture else Path(sys.argv[1])
out=Path(sys.argv[2]);out.mkdir(parents=True,exist_ok=True)
if is_fixture:data=base64.b64decode((fixture/"prefix-4096.bin.b64").read_text())
else:
    with source.open("rb") as handle:data=handle.read(4096)
assert data[:4]==b"BINP" and len(data)==4096
prefix=out/"january-prefix.bin";prefix.write_bytes(data)
command=[sys.argv[3],str(prefix)] if len(sys.argv)>3 else ["cargo","run","--release","--locked","--manifest-path","coach4/datagen/scale-audit/Cargo.toml","--",str(prefix)]
done=subprocess.run(command,check=True,capture_output=True,text=True)
rows=list(csv.DictReader(io.StringIO(done.stdout),delimiter="\t"));assert len(rows)==64
raw_rows=[{"fen":r["fen"],"stm_score":int(r["stm_score"]),"ply":int(r["ply"]),"stm_result":int(r["stm_result"])} for r in rows]
if is_fixture:
    golden=json.loads((fixture/"decoded-64.json").read_text())
    assert raw_rows==golden["rows"]
    assert hashlib.sha256(data).hexdigest()==golden["prefixSha256"]
for row in rows:
    score=int(row["stm_score"]);white=row["fen"].split()[1]=="w"
    row["white_score"]=score if white else -score
    row["in_original_trainer_score_filter"]=abs(score)<=10000
    p=1/(1+math.exp(-score/400));row["trainer_stm_target"]=p
    row["trainer_white_target"]=p if white else 1-p
    row["default_blended_stm_target"]=0.7*p+0.3*((int(row["stm_result"])+1)/2)
    if 0<p<1:assert abs(400*math.log(p/(1-p))-score)<1e-6
assert {r["fen"].split()[1] for r in rows}=={"w","b"}
report={"source":str(source),
    "sourceFileBytes":9184785274 if is_fixture else source.stat().st_size,"prefixBytes":len(data),"prefixSha256":hashlib.sha256(data).hexdigest(),
    "datasetSha256ProvidedBySir":"8278a51bfb9de55d64b59b025fae99f75cc4aa311fe7e1fd17a6c5bf66c1d7d3","license":"ODbL-1.0",
    "decoder":"sfbinpack 0.6.5 (exact trainer dependency)","rows":rows,
    "interpretation":"Verifies decoded score orientation and trainer sigmoid(score/400) inverse; NOT empirical calibration against original Leela WDL, absent from this binpack."}
(out/"score-unit-binpack-audit.json").write_text(json.dumps(report,indent=2))
print("BINPACK_SCALE_AUDIT "+json.dumps(report))
