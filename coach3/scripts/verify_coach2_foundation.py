"""Validate isolated Rust Coach2 foundation against frozen JS export; no search."""
from __future__ import annotations
import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
import subprocess
from validate_coach2_reference import SOURCE, rounded_psq, require

FIELDS=("raw_material","minor_imbalance","material","midgame","endgame","phase_units","phase","piece_squares")
NAMES=("PawnTable","KnightTable","BishopTable","RookTable","QueenTable","KingMiddleGameTable")
ENDS=("PawnEndGameTable","KnightEndGameTable","BishopEndGameTable","RookEndGameTable","QueenEndGameTable","KingEndGameTable")
def parse_tsv(text, fields, count):
    reader=csv.DictReader(io.StringIO(text),delimiter="\t")
    require(reader.fieldnames == list(fields), "Rust exporter headers differ")
    rows=list(reader)
    require(len(rows)==count,"Rust exporter count differs")
    require(all(None not in row and all(value is not None for value in row.values()) for row in rows),"Malformed Rust TSV")
    result=[]
    for row in rows:
        result.append({key:int(value) for key,value in row.items()})
    return result

def expected(row):
    return dict(zip(FIELDS,(row["rawMaterial"],row["minorImbalance"],row["score"]["material"]["total"],
               row["psqMG"],row["psqEG"],row["phaseUnits"],row["phase"],row["score"]["position"]["pieceSquares"])))

def compare(actual,wanted):
    require(actual == wanted,"Rust foundation differs: "+str({"actual":actual,"expected":wanted}))

def run(executable,*args):
    result=subprocess.run([str(executable),*args],check=True,capture_output=True,text=True,timeout=15)
    require(not result.stderr.strip(),"Rust probe stderr not empty")
    return result.stdout

def validate(executable,directory):
    independent=json.loads((directory/"independent-validation.json").read_text())
    require(independent["status"]=="PASS" and independent["source"]==SOURCE and independent["independentLegalRows"]==56,"Independent reference validation missing")
    rows=[json.loads(line) for line in (directory/"reference.jsonl").read_text().splitlines()]
    parameters=json.loads((directory/"parameters.json").read_text())
    require(len(rows)==56 and parameters["source"]==SOURCE,"Frozen corpus source/count differs")
    before=hashlib.sha256(executable.read_bytes()).hexdigest()
    for argument in ([],["not-a-fen"],["--tables","extra"]):
        rejected=subprocess.run([str(executable),*argument],capture_output=True,text=True,timeout=15)
        require(rejected.returncode != 0,"Malformed probe command accepted")
    tables=parse_tsv(run(executable,"--tables"),("piece","square","midgame","endgame"),384)
    for index,row in enumerate(tables):
        p,s=divmod(index,64)
        compare(row,dict(piece=p,square=s,midgame=parameters["pst"][NAMES[p]][s],endgame=parameters["pst"][ENDS[p]][s]))
    rounding=parse_tsv(run(executable,"--rounding"),("numerator","symmetric"),1921)
    for n,row in zip(range(-960,961),rounding):
        compare(row,dict(numerator=n,symmetric=rounded_psq(n)))
    comparisons=[]
    for row in rows:
        require(row["source"]==SOURCE,"Mixed source in reference")
        actual=parse_tsv(run(executable,row["finalFen"]),FIELDS,1)[0]
        wanted=expected(row);compare(actual,wanted)
        comparisons.append(dict(id=row["id"],expected=wanted,actual=actual))
    require(hashlib.sha256(executable.read_bytes()).hexdigest()==before,"Prepared probe binary changed")
    report=dict(status="PASS",source=SOURCE,probeSha256=before,positionRows=56,tableValues=768,roundingCases=1921,
                invalidCommandsRejected=3,searchesGames=0,comparisons=comparisons,
                scope="Material including minor corrections,phase,tuned PSTs only;not full evaluation/search/strength acceptance")
    (directory/"rust-foundation-parity.json").write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,indent=2));return report
if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--executable",type=Path,required=True)
    parser.add_argument("--input",type=Path,required=True)
    args=parser.parse_args();validate(args.executable.resolve(),args.input.resolve())
