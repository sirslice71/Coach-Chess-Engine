"""Compare ported default components and scaling against both frozen corpora."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
from verify_coach2_foundation import FIELDS,parse_tsv,compare,expected,run
from validate_coach2_reference import SOURCE,require
EXTRA=("white_material","black_material","king_castled","pawn_shield","king_safety","mop_up","king_total","bishop_pair")
MOBILITY=("mob_knights","mob_bishops","mob_rooks","mob_queens","mob_total")
FULL=("rawTotal","material.total","opening.centerOccupation","opening.development","opening.bishopFreedom",
 "opening.queenDiscipline","opening.castlingLiveReadiness","opening.castlingCompleteHistory","opening.castlingAbortedHistory",
 "opening.castlingHistoricalTotal","opening.castlingUrgency","opening.tempo","opening.coordination","opening.total",
 "position.pieceSquares","position.activity","position.space","position.openFiles","position.bishopPair",
 "position.rookConnection","position.outposts","position.total","king.castled","king.pawnShield","king.safety",
 "king.mopUp","king.total","pawns.passed","pawns.promotionDanger","pawns.stopperQuality","pawns.advance",
 "pawns.distantKing","pawns.isolated","pawns.doubled","pawns.backward","pawns.connected","pawns.total",
 "mobility.knights","mobility.bishops","mobility.rooks","mobility.queens","mobility.total","tactics.hanging",
 "tactics.threats","tactics.total","endgameScale","total")
ALWAYS_ZERO=("tactics.pins","tactics.forks","tactics.discovered","mobility.legalMoves")
CATEGORIES=("material","opening","position","king","pawns","mobility","tactics")
def leaf(score,path):
    for part in path.split("."):score=score[part]
    require(isinstance(score,int) and not isinstance(score,bool),"Non-integer reference leaf "+path)
    return score
def wanted_full(row):
    score=row["score"]
    require(row["rawTotal"]==sum(score[c]["total"] for c in CATEGORIES),"Reference rawTotal is not the category sum")
    require(all(leaf(score,path)==0 for path in ALWAYS_ZERO),"Released always-zero leaf became nonzero")
    return {path:(row["rawTotal"] if path=="rawTotal" else leaf(score,path)) for path in FULL}
def wanted(row):
    k=row["score"]["king"]
    mob=row["score"]["mobility"]
    return {**expected(row),**dict(zip(EXTRA,(row["whiteMaterial"],row["blackMaterial"],k["castled"],
     k["pawnShield"],k["safety"],k["mopUp"],k["total"],row["score"]["position"]["bishopPair"]))),
     **dict(zip(MOBILITY,(mob["knights"],mob["bishops"],mob["rooks"],mob["queens"],mob["total"])))}
def validate(executable,directories):
    before=hashlib.sha256(executable.read_bytes()).hexdigest()
    all_rows=[]
    for directory in directories:
        audit=(directory/"records.jsonl").exists()
        gate=json.loads((directory/("independent-audit.json" if audit else "independent-validation.json")).read_text())
        require(gate["status"]=="PASS" and gate["source"]==SOURCE,"Missing independent reference gate")
        rows=[json.loads(line) for line in (directory/("records.jsonl" if audit else "reference.jsonl")).read_text().splitlines()]
        if audit:
            require(len(rows)==167 and gate["independentRows"]==167,"Audit reference changed")
            rows=[row for row in rows if row["env"]=={}];require(len(rows)==154,"Default audit role count")
        else:
            require(len(rows)==56 and gate["independentLegalRows"]==56,"Original reference changed")
        all_rows.extend(rows)
    require(len(all_rows)==210,"Combined component corpus changed")
    rounding=parse_tsv(run(executable,"--rounding-js"),("numerator","javascript"),1921)
    for n,row in zip(range(-960,961),rounding):
        compare(row,dict(numerator=n,javascript=(n+12)//24))
    comparisons=[]
    for row in all_rows:
        require(row["source"]==SOURCE,"Mixed reference")
        actual=parse_tsv(run(executable,"--components",row["finalFen"]),FIELDS+EXTRA+MOBILITY,1)[0]
        compare(actual,wanted(row))
        scaled=parse_tsv(run(executable,"--scale",str(row["rawTotal"]),row["finalFen"]),("endgame_scale","scaled_total"),1)[0]
        compare(scaled,dict(endgame_scale=row["score"]["endgameScale"],scaled_total=row["score"]["total"]))
        full=parse_tsv(run(executable,"--full",row["finalFen"]),FULL,1)[0]
        compare(full,wanted_full(row))
        comparisons.append(dict(id=row["id"],actual=actual,scale=scaled,full=full))
    require(hashlib.sha256(executable.read_bytes()).hexdigest()==before,"Prepared probe changed")
    report=dict(status="PASS",source=SOURCE,probeSha256=before,rows=210,componentFields=21,
                mobilityFields=5,fullEvaluationFields=len(FULL),fullEvaluationRows=210,scalingRows=210,jsRoundingCases=1921,
                comparisons=comparisons,searchesGames=0,
                scope="Default full static evaluation parity (every released leaf,rawTotal,scale,total);not search or strength")
    out=directories[0]/"rust-components-parity.json"
    out.write_text(json.dumps(report,indent=2)+"\n");print(json.dumps(report,indent=2));return report
if __name__=="__main__":
    parser=argparse.ArgumentParser();parser.add_argument("--executable",type=Path,required=True)
    parser.add_argument("--reference",type=Path,action="append",required=True)
    args=parser.parse_args();validate(args.executable.resolve(),args.reference)
