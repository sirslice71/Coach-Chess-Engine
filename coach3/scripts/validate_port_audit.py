"""Approve external audit positions independently before released-JS evaluation."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path
import chess
from validate_coach2_reference import SOURCE, require, validate_row

START=chess.STARTING_FEN
ROLLBACKS=("COACH_STOPPER_CAP","COACH_CASTLE_HISTORY_FIX","COACH_TRAPPED_ROOK","COACH_ENDGAME_SCALING","COACH_MINOR_IMBALANCE","COACH_MINOR_FOR_PAWNS")
def environment(value):
    require(isinstance(value,dict),"Environment must be object")
    require(not value or (len(value)==1 and next(iter(value)) in ROLLBACKS and next(iter(value.values()))=="0"),"Only six declared single-off rollbacks permitted")
    return value

def approved_case(identifier,fen,moves,env,origin,source_id,expected_fen=None,flip_of=None):
    require(isinstance(identifier,str) and identifier and isinstance(moves,list),"Malformed case")
    require(all(isinstance(move,str) and len(move) in (4,5) for move in moves),"Malformed moves")
    board=chess.Board(START if fen=="startpos" else fen)
    require(board.is_valid(),"Invalid positive initial position: "+identifier)
    initial=board.fen(en_passant="fen")
    for text in moves:
        move=chess.Move.from_uci(text)
        require(move in board.legal_moves,"Illegal history: "+identifier+" "+text)
        board.push(move)
        require(board.is_valid(),"Invalid replay state")
    final=board.fen(en_passant="fen")
    if expected_fen is not None:
        require(final==expected_fen,"Supplied final FEN disagrees: "+identifier)
    return dict(id=identifier,fen=initial,moves=moves,env=environment(env),origin=origin,sourceID=source_id,
                expectedFen=final,legalMoves=sorted(move.uci() for move in board.legal_moves),flipOf=flip_of,
                normativeThreefold=board.is_repetition(3),normativeCheckmate=board.is_checkmate())

def flip_fen(fen):
    board=chess.Board(fen)
    # Board.mirror flips colours,turn,castling and EP in independent rules code.
    mirrored=board.mirror()
    return mirrored.fen(en_passant="fen")
def flip_move(text):
    move=chess.Move.from_uci(text)
    return chess.Move(chess.square_mirror(move.from_square),chess.square_mirror(move.to_square),promotion=move.promotion).uci()

def prepare(muse,claude):
    require(len(muse)==125 and len(claude)==22,"Input inventory mismatch")
    rows=[];rejected=[]
    for item in muse:
        rows.append(approved_case("muse:"+item["id"],item["fen"],item["moves"],item.get("env",{}),"muse",item["id"],
                                  flip_of=("muse:"+item["flipOf"]) if item.get("flipOf") else None))
    for item in claude:
        if item.get("expected_correct",{}).get("accepted") is False:
            board=chess.Board(item["initial_fen"])
            require(not board.is_valid() and item["final_fen"] is None,"Negative fixture is not independently illegal")
            rejected.append(dict(id=item["id"],status="REJECTED_BEFORE_COACH2",boardStatus=int(board.status())))
            continue
        base=approved_case("claude:"+item["id"],item["initial_fen"],item["moves"],{},"claude",item["id"],item["final_fen"])
        rows.append(base)
        rows.append(approved_case(base["id"]+"~flip",flip_fen(base["fen"]),[flip_move(move) for move in base["moves"]],{},
                                 "claude-flip",item["id"],flip_of=base["id"]))
    require(len(rows)==167 and len({row["id"] for row in rows})==167 and len(rejected)==1,"Approval inventory mismatch")
    require(sum(not row["env"] for row in rows)==154,"Default approval count")
    return dict(status="PASS",source=SOURCE,rows=rows,rejected=rejected,scope="Input legality,not an evaluation oracle")

def verify(directory,approved):
    require(approved["status"]=="PASS" and approved["source"]==SOURCE,"Missing approved input")
    rows=[json.loads(line) for line in (directory/"records.jsonl").read_text().splitlines()]
    parameters=json.loads((directory/"parameters.json").read_text())
    require(parameters["source"]==SOURCE and len(rows)==167,"Export source/count differs")
    by_id={row["id"]:row for row in rows}
    require(len(by_id)==167 and set(by_id)=={row["id"] for row in approved["rows"]},"Export IDs differ")
    for item in approved["rows"]:
        row=by_id[item["id"]]
        require(row["finalFen"]==item["expectedFen"] and row["legalMoves"]==item["legalMoves"],"Independent replay/move set differs")
        require(row["env"]==item["env"],"Mixed reference settings")
        params=parameters
        # Only the material correction rollback changes these foundation checks.
        if "COACH_MINOR_IMBALANCE" in item["env"] or "COACH_MINOR_FOR_PAWNS" in item["env"]:
            require(row["rawMaterial"]+row["minorImbalance"]==row["score"]["material"]["total"],"Rollback material sum")
        validate_row(row,params)
    negative=approved["rejected"][0]["id"]
    require(not any(negative in row["id"] for row in rows),"Illegal negative case reached Coach2")
    result=dict(status="PASS",source=SOURCE,independentRows=len(rows),defaultRows=154,rollbackRows=13,
                negativeRejectedBeforeCoach2=1,searchesGamesRustBuilds=0,
                scope="Independent legality/material/PST/phase and all recorded rollback/default rows;not original full Muse output-byte comparison")
    (directory/"independent-audit.json").write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result,indent=2));return result

if __name__=="__main__":
    parser=argparse.ArgumentParser();parser.add_argument("mode",choices=("prepare","verify"))
    parser.add_argument("--muse",type=Path);parser.add_argument("--claude",type=Path)
    parser.add_argument("--approved",type=Path,required=True);parser.add_argument("--output",type=Path)
    args=parser.parse_args()
    if args.mode=="prepare":
        require(not args.approved.exists(),"Fresh approval required")
        result=prepare(json.loads(args.muse.read_text()),json.loads(args.claude.read_text()))
        result["inputDigests"]={key:hashlib.sha256(path.read_bytes()).hexdigest() for key,path in (("muse",args.muse),("claude",args.claude))}
        args.approved.parent.mkdir(parents=True,exist_ok=True)
        args.approved.write_text(json.dumps(result,indent=2)+"\n")
        print(json.dumps(dict(status=result["status"],approvedRows=len(result["rows"]),rejected=result["rejected"]),indent=2))
    else:
        verify(args.output,json.loads(args.approved.read_text()))
