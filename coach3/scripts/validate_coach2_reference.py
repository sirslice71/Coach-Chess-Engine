"""Independent legal replay, material/PST/phase and score-export validation."""
from __future__ import annotations
import argparse
import hashlib
import json
import math
from pathlib import Path
import chess

SOURCE = "efc9907e55ab2f4550b71d1cc767c6eb3c0932dd"
CATEGORIES = ("material", "opening", "position", "king", "pawns", "mobility", "tactics")
TABLES = {chess.PAWN:("PawnTable","PawnEndGameTable"),chess.KNIGHT:("KnightTable","KnightEndGameTable"),
          chess.BISHOP:("BishopTable","BishopEndGameTable"),chess.ROOK:("RookTable","RookEndGameTable"),
          chess.QUEEN:("QueenTable","QueenEndGameTable"),chess.KING:("KingMiddleGameTable","KingEndGameTable")}
WEIGHTS = {chess.PAWN:0,chess.KNIGHT:1,chess.BISHOP:1,chess.ROOK:2,chess.QUEEN:4,chess.KING:0}

def require(condition, message):
    if not condition:
        raise ValueError(message)

def leaves(value, prefix=""):
    result = {}
    require(isinstance(value, dict), "Score object required")
    for key, item in value.items():
        name = f"{prefix}.{key}" if prefix else key
        if isinstance(item, dict):
            result.update(leaves(item, name))
        else:
            require(isinstance(item, (int, float)) and not isinstance(item, bool) and math.isfinite(item), f"Invalid numeric leaf {name}")
            result[name] = item
    return result

def replay(row):
    board = chess.Board(row["initialFen"])
    require(board.is_valid(), "Invalid initial FEN")
    for text in row["moves"]:
        move = chess.Move.from_uci(text)
        require(move in board.legal_moves, "Illegal full-history move")
        board.push(move)
    require(board.is_valid(), "Invalid final position")
    require(board.fen(en_passant="fen") == row["finalFen"], "Final FEN/history mismatch")
    require(sorted(m.uci() for m in board.legal_moves) == row["legalMoves"], "Independent legal move set differs")
    require(("w" if board.turn else "b") == row["sideToMove"], "Score-side metadata mismatch")
    return board

def rounded_psq(numerator):
    return (1 if numerator >= 0 else -1) * ((abs(numerator) + 12) // 24)

def validate_row(row, parameters):
    require(row["source"] == SOURCE, "Wrong reference source")
    require(row["scoreConvention"] == "white-relative centipawns", "Wrong score convention")
    board = replay(row)
    mg = eg = units = material = 0
    for square, piece in board.piece_map().items():
        sign = 1 if piece.color else -1
        units += WEIGHTS[piece.piece_type]
        material += sign * parameters["pieceValues"][str(piece.piece_type)]
        source_square = square ^ 56
        mirrored = piece.piece_type != chess.PAWN
        index = (source_square ^ 56) if piece.color == mirrored else source_square
        mid, end = TABLES[piece.piece_type]
        mg += sign * parameters["pst"][mid][index]
        eg += sign * parameters["pst"][end][index]
    require((mg, eg, units) == (row["psqMG"], row["psqEG"], row["phaseUnits"]), "Independent PST/phase sums differ")
    phase = min(24, units)
    require(row["phase"] == phase, "Phase clamp differs")
    require(row["rawMaterial"] == material, "Material reconstruction differs")
    score = row["score"]
    require(leaves(score) == row["leaves"], "Flattened numeric terms differ")
    require(score["material"]["total"] == material + row["minorImbalance"], "Minor/material sum differs")
    require(score["position"]["pieceSquares"] == rounded_psq(mg * phase + eg * (24-phase)), "Aggregate symmetric PST rounding differs")
    raw = sum(score[name]["total"] for name in CATEGORIES)
    require(raw == row["rawTotal"], "Category total differs")
    scale = score["endgameScale"]
    require(scale in (0, 8, 32, 48, 64), "Unexpected released scale")
    require(score["total"] == (raw if scale == 64 else math.trunc(raw * scale / 64)), "Endgame scaling differs")

def validate(directory, reference):
    report = json.loads((directory / "report.json").read_text(encoding="utf-8"))
    parameters = json.loads((directory / "parameters.json").read_text(encoding="utf-8"))
    rows = [json.loads(line) for line in (directory / "reference.jsonl").read_text(encoding="utf-8").splitlines()]
    require(report["status"] == "PASS" and report["source"] == SOURCE and parameters["source"] == SOURCE, "Reference provenance")
    require(report["rows"] == len(rows) == 40 and report["baseCases"] == 20, "Corpus inventory differs")
    require(report["defaultsOnly"] is True and report["searchesGamesRustBuilds"] == 0, "Wrong scope")
    ids = {row["id"] for row in rows}
    require(len(ids) == 40, "Duplicate corpus IDs")
    expected = {"js/core/board.js","js/core/fen.js","js/core/piece.js","js/engine/evaluation.js","js/engine/evalconstants.js","js/engine/pst.js","js/engine/trappedrook.js","js/engine/attack.js","js/engine/movegen.js","js/engine/legalmovegen.js","js/engine/zobrist.js"}
    require({item["path"] for item in report["sourceFiles"]} == expected and len(report["sourceFiles"]) == len(expected), "Source inventory differs")
    for item in report["sourceFiles"]:
        require(hashlib.sha256((reference / item["path"]).read_bytes()).hexdigest() == item["sha256"], "Source checksum mismatch")
    for row in rows:
        validate_row(row, parameters)
    sums = [item["totalSum"] for item in report["symmetry"]]
    require(len(sums) == 20, "Colour pair count")
    result = {"status":"PASS","source":SOURCE,"independentLegalRows":len(rows),"materialPstPhaseRows":len(rows),
              "nonzeroColourTotalPairs":sum(value != 0 for value in sums),
              "interpretation":"Reference quirks reported,not silently repaired; no Rust parity or strength claim"}
    (directory / "independent-validation.json").write_text(json.dumps(result, indent=2)+"\n", encoding="utf-8")
    print(json.dumps(result, indent=2))
    return result

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True, type=Path)
    parser.add_argument("--reference", required=True, type=Path)
    args = parser.parse_args()
    validate(args.input, args.reference)
