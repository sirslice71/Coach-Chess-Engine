"""Unchanged depth/PV method from the accepted 100-position mate sweep."""
import hashlib
import json
from pathlib import Path
import subprocess
import time
import chess

PLAN = json.loads((Path(__file__).resolve().parent / "plan.json").read_text())
MATE_THRESHOLD = 90000
MATE = 100000

def replay(fen, pv):
    board = chess.Board(fen)
    past_draw = False
    for uci in pv:
        if (board.is_game_over(claim_draw=False) or board.is_fifty_moves()
                or board.is_repetition(3)):
            past_draw = True
        board.push_uci(uci)
    winner = None
    if board.is_checkmate() and not past_draw:
        winner = "black" if board.turn == chess.WHITE else "white"
    return {"pvCheckmate": winner is not None, "pvWinner": winner,
            "pvPlies": len(pv), "pvPastRuleDraw": past_draw, "pvTerminalFen": board.fen()}


def observation(row, fixture, requested):
    assert row["depth"] <= requested
    board = chess.Board(fixture["fen"])
    if row["best"] is not None:
        assert chess.Move.from_uci(row["best"]) in board.legal_moves
    terminal = replay(fixture["fen"], row["pv"])
    root_winner = "white" if board.turn else "black"
    winner = root_winner if fixture["expectedMate"] > 0 else ("black" if board.turn else "white")
    mate_class = MATE_THRESHOLD <= abs(row["score"]) <= MATE
    side_score = row["score"] if board.turn == chess.WHITE else -row["score"]
    correct_sign = (side_score > 0) == (fixture["expectedMate"] > 0)
    result = {k: v for k, v in row.items() if k != "root"}
    result.update(terminal)
    result.update({"requestedDepth": requested, "scoreSideToMove": side_score, "mateClass": mate_class,
                   "referenceSignMate": mate_class and correct_sign,
                   "completeReferenceMatingPv": terminal["pvWinner"] == winner,
                   "wrongSignMate": mate_class and not correct_sign, "status": "ok"})
    return result


def measure(exe, fixture, timeout):
    records = []
    first_mate = None
    first_pv = None
    for depth in range(1, PLAN["maxRequestedDepth"] + 1):
        job = "%s-d%d\t%s\t\t%d\n" % (fixture["id"], depth, fixture["fen"], depth)
        start = time.monotonic()
        try:
            done = subprocess.run([str(exe.resolve())], input=job.encode(), capture_output=True,
                                  check=True, timeout=timeout)
            rows = [json.loads(line) for line in done.stdout.splitlines()]
            assert len(rows) == 1
            record = observation(rows[0], fixture, depth)
            record["stdoutSha256"] = hashlib.sha256(done.stdout).hexdigest()
            record["seconds"] = round(time.monotonic() - start, 3)
        except subprocess.TimeoutExpired:
            records.append({"requestedDepth": depth, "status": "timeout", "seconds": timeout})
            break
        except (subprocess.CalledProcessError, ValueError, AssertionError) as exc:
            records.append({"requestedDepth": depth, "status": "error", "error": repr(exc)})
            break
        records.append(record)
        if first_mate is None and record["referenceSignMate"]:
            first_mate = depth
        if first_pv is None and record["completeReferenceMatingPv"]:
            first_pv = depth
        if first_mate is not None and first_pv is not None:
            break
    complete = records[-1]["status"] == "ok" and (
        first_mate is not None and first_pv is not None
        or records[-1]["requestedDepth"] == PLAN["maxRequestedDepth"])
    return {"firstMateDepth": first_mate, "firstCompletePvDepth": first_pv,
            "completeMeasurement": complete, "rows": records}


def compare(off, pawn):
    if off is None and pawn is None:
        return "neither"
    if pawn is None:
        return "pawn_missing"
    if off is None:
        return "off_missing"
    return "later" if pawn > off else "earlier" if pawn < off else "equal"


