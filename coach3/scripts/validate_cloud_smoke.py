"""Independent cloud smoke validation. Uses external chess 1.11.2 for rules."""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import statistics
from pathlib import Path

import chess
import chess.pgn

REFERENCE = "Reference Coach3"
CANDIDATE = "Candidate Coach3"
PLAYERS = {REFERENCE, CANDIDATE}
WIRE = re.compile(r"^(\d+)\s+([<>])(.+)\((\d+)\):\s*(.*)$")
BAD = re.compile(
    r"\bwarning\b|\berror\b|\bstalled\b|\bdisconnected\b|\bcrashed\b|"
    r"\bforfeit\b|loses on time|illegal move|position rejected|go rejected|search worker failed",
    re.IGNORECASE,
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest().upper()


def fen_key(board: chess.Board) -> str:
    return " ".join(board.fen(en_passant="legal").split()[:4])


def push_legal_uci(board: chess.Board, text: str) -> chess.Move:
    move = board.parse_uci(text)
    require(move in board.legal_moves, f"Illegal/null UCI move: {text}")
    board.push(move)
    return move


def position_command(command: str) -> chess.Board:
    tokens = command.split()
    require(tokens and tokens[0] == "position", "Missing position command")
    if len(tokens) >= 2 and tokens[1] == "startpos":
        board, index = chess.Board(), 2
    else:
        require(len(tokens) >= 8 and tokens[1] == "fen", "Malformed FEN command")
        board, index = chess.Board(" ".join(tokens[2:8])), 8
    require(board.is_valid(), "Invalid initial protocol position")
    if index < len(tokens):
        require(tokens[index] == "moves", "Unexpected position tokens")
        for text in tokens[index + 1:]:
            push_legal_uci(board, text)
    return board


def protocol_replies(path: Path, budget_ms: int, margin_ms: int) -> list[dict]:
    pending, boards, advertised = {}, {}, {}
    replies = []
    last_receipt = last_tick = -1.0
    for line_number, text in enumerate(path.read_text(encoding="utf-8-sig").splitlines(), 1):
        row = json.loads(text)
        receipt = row.get("elapsedMs")
        require(type(receipt) in (int, float) and math.isfinite(receipt), "Invalid receipt time")
        require(receipt >= last_receipt, "Receipt timestamps moved backwards")
        last_receipt = receipt
        line = row.get("line")
        require(isinstance(line, str), "Missing protocol text")
        require(not BAD.search(line), f"Manager/engine failure at line {line_number}: {line}")
        match = WIRE.fullmatch(line)
        if not match:
            continue
        tick, direction, player, engine_id, command = match.groups()
        tick = int(tick)
        player = player.strip()
        require(tick >= last_tick, "Manager timestamps moved backwards")
        last_tick = tick
        require(player in PLAYERS, f"Unexpected engine: {player}")
        tokens = command.split()
        if not tokens:
            continue
        if direction == ">":
            if tokens[0] == "ucinewgame":
                require(engine_id not in pending, "New game while search pending")
                boards.pop(engine_id, None)
            elif tokens[0] == "position":
                require(engine_id not in pending, "Position changed while search pending")
                boards[engine_id] = position_command(command)
            elif tokens[0] == "go":
                require(tokens == ["go", "movetime", str(budget_ms)], "Unexpected search/time policy")
                require(engine_id in boards and engine_id not in pending, "Unpaired go command")
                require(advertised.get(engine_id, set()) >= {"Hash", "Threads"}, "Missing controlled options")
                pending[engine_id] = {
                    "player": player, "engineId": engine_id, "board": boards[engine_id].copy(),
                    "managerStartMs": tick, "receiptStartMs": receipt, "info": {},
                }
            elif tokens[0] == "setoption":
                for option, expected in (("Hash", "32"), ("Threads", "1")):
                    if tokens[:3] == ["setoption", "name", option]:
                        require(tokens == ["setoption", "name", option, "value", expected], "Unexpected engine setting")
        else:
            if tokens[:2] == ["option", "name"]:
                if len(tokens) >= 3 and tokens[2] in {"Hash", "Threads"}:
                    advertised.setdefault(engine_id, set()).add(tokens[2])
            elif tokens[0] == "info" and engine_id in pending and tokens[1:2] != ["string"]:
                state = pending[engine_id]
                info = dict(state["info"])
                for key in ("depth", "nodes", "time"):
                    if key in tokens:
                        info[key] = int(tokens[tokens.index(key) + 1])
                        require(info[key] >= 0, f"Negative info {key}")
                if "score" in tokens:
                    index = tokens.index("score")
                    kind, value = tokens[index + 1:index + 3]
                    require(kind in {"cp", "mate"}, "Unknown score kind")
                    info["score"] = {"kind": kind, "value": int(value)}
                if "pv" in tokens:
                    pv = tokens[tokens.index("pv") + 1:]
                    board = state["board"].copy(stack=False)
                    for move in pv:
                        push_legal_uci(board, move)
                    info["pv"] = pv
                state["info"] = info
            elif tokens[0] == "bestmove":
                require(engine_id in pending, "Unsolicited bestmove")
                state = pending.pop(engine_id)
                board = state.pop("board")
                require(len(tokens) in (2, 4), "Malformed bestmove")
                require(tokens[1] != "0000", "No-move reply in a playable match")
                move = board.parse_uci(tokens[1])
                require(move in board.legal_moves, "Illegal protocol bestmove")
                if len(tokens) == 4:
                    require(tokens[2] == "ponder", "Unexpected bestmove suffix")
                    child = board.copy()
                    child.push(move)
                    ponder = child.parse_uci(tokens[3])
                    require(ponder in child.legal_moves, "Illegal/null ponder suggestion")
                elapsed = tick - state.pop("managerStartMs")
                reported = state["info"].get("time", 0)
                require(elapsed <= budget_ms + margin_ms, f"Manager duration over budget: {player} {elapsed} ms")
                require(reported <= budget_ms + margin_ms, f"Reported duration over budget: {player} {reported} ms")
                state.update({
                    "fen": board.fen(en_passant="legal"), "uci": board.uci(move),
                    "managerElapsedMs": elapsed,
                    "receiptElapsedMs": receipt - state.pop("receiptStartMs"),
                })
                replies.append(state)
    require(not pending, "Missing bestmove responses")
    require(replies, "No completed searches")
    return replies


def validate_config(config: dict, directory: Path, pairs: int, max_moves: int) -> None:
    require(isinstance(config, dict), "Configuration is not an object")
    expected = {
        "mode": "run", "pairs": pairs, "games": pairs * 2, "seed": 20261215,
        "maxMovesAdjudication": max_moves, "hashMb": 32, "threads": 1,
        "concurrency": 1, "timeMarginMs": 20, "openingPolicyId": "smoke16",
    }
    for key, value in expected.items():
        require(type(config.get(key)) is type(value) and config.get(key) == value, f"Wrong configuration: {key}")
    for key, value in (("cloud", True), ("ponder", False), ("pairedColors", True),
                       ("timingEligible", False), ("debugProtocol", True)):
        require(config.get(key) is value, f"Wrong boolean policy: {key}")
    require(config.get("fixedSecondsPerMove") == 0.2, "Wrong movetime")
    for key in ("referenceSha256", "candidateSha256", "labSha256", "cuteChessSha256", "openingsSha256"):
        require(re.fullmatch(r"[0-9A-Fa-f]{64}", config.get(key, "")) is not None, f"Invalid {key}")
    require(config["referenceSha256"].upper() != config["candidateSha256"].upper(), "Identical engine binaries")
    require(config["openingsSha256"].upper() == digest(directory / "openings.epd"), "Opening hash mismatch")
    arguments = config.get("arguments", [])
    require(isinstance(arguments, list), "Missing manager arguments")
    for flag, value in (("-games", "2"), ("-rounds", str(pairs)), ("-repeat", "2"),
                        ("-concurrency", "1"), ("-srand", "20261215"), ("-maxmoves", str(max_moves))):
        require(arguments.count(flag) == 1, f"Missing/duplicate {flag}")
        index = arguments.index(flag)
        require(index + 1 < len(arguments) and arguments[index + 1] == value, f"Wrong {flag}")
    for prefix, value in (("st=", "st=0.2"), ("timemargin=", "timemargin=20"),
                          ("option.Hash=", "option.Hash=32"), ("option.Threads=", "option.Threads=1")):
        require([x for x in arguments if x.startswith(prefix)] == [value], f"Wrong {prefix} setting")
    require("-ponder" not in arguments and "ponder" not in arguments, "Ponder enabled")
    require(not any(x.startswith("tc=") for x in arguments), "Unexpected time control")
    require(arguments[:2] == ["-debug", "all"], "Debug protocol missing")


def validate_run(directory: Path, pairs: int = 16, max_moves: int = 100) -> dict:
    require(chess.__version__ == "1.11.2", "Wrong independent rules-library version")
    config = load_json(directory / "config.json")
    validate_config(config, directory, pairs, max_moves)
    completion = load_json(directory / "completion.json")
    require(isinstance(completion, dict) and completion.get("exitCode") == 0, "Manager did not exit cleanly")
    starts = []
    for line in (directory / "openings.epd").read_text(encoding="utf-8-sig").splitlines():
        board = chess.Board()
        board.set_epd(line)
        require(board.is_valid() and any(board.legal_moves), "Invalid opening")
        starts.append(fen_key(board))
    require(len(starts) == pairs and len(set(starts)) == pairs, "Recycled/incomplete opening plan")
    replies = protocol_replies(directory / "protocol.jsonl", 200, 20)
    games = []
    with (directory / "match.pgn").open(encoding="utf-8-sig") as stream:
        while (game := chess.pgn.read_game(stream)) is not None:
            require(not game.errors, "PGN parser errors")
            games.append(game)
    require(len(games) == pairs * 2, "Incomplete/extra PGN games")
    wins = losses = draws = index = 0
    for number, game in enumerate(games):
        require({game.headers.get("White"), game.headers.get("Black")} == PLAYERS, "Unexpected PGN players")
        require(game.headers.get("Result") in {"1-0", "0-1", "1/2-1/2"}, "Incomplete game")
        board = game.board()
        require(type(board) is chess.Board and not board.chess960, "Unexpected game variant")
        require(board.is_valid() and fen_key(board) == starts[number // 2], "Wrong paired start")
        if number % 2:
            require(game.headers["White"] == games[number - 1].headers["Black"], "Colors not swapped")
        plies = 0
        for move in game.mainline_moves():
            require(index < len(replies), "Missing protocol reply for PGN move")
            reply = replies[index]
            player = game.headers["White" if board.turn else "Black"]
            require(reply["player"] == player, "PGN/protocol player mismatch")
            require(reply["fen"] == board.fen(en_passant="legal"), "PGN/protocol position mismatch")
            require(move in board.legal_moves and reply["uci"] == board.uci(move), "PGN/protocol move mismatch")
            board.push(move)
            index += 1
            plies += 1
        require(plies > 0, "Empty match game")
        result = game.headers["Result"]
        outcome = board.outcome(claim_draw=True)
        if result == "1/2-1/2":
            require((outcome is not None and outcome.result() == result) or plies >= 2 * max_moves - 1, "Unexplained early draw")
            draws += 1
        else:
            require(outcome is not None and outcome.result() == result, "Non-natural decisive result")
            candidate_won = (result == "1-0") == (game.headers["White"] == CANDIDATE)
            wins += int(candidate_won)
            losses += int(not candidate_won)
    require(index == len(replies), "Extra protocol moves after PGN")
    observations = {}
    for player in (REFERENCE, CANDIDATE):
        rows = [row for row in replies if row["player"] == player]
        require(rows, "Missing engine observations")
        observations[player] = {
            "moves": len(rows),
            "medianCompletedDepth": statistics.median(row["info"].get("depth", 0) for row in rows),
            "maxManagerElapsedMs": max(row["managerElapsedMs"] for row in rows),
            "maxReportedInfoMs": max(row["info"].get("time", 0) for row in rows),
            "missingCompletedDepth": sum("depth" not in row["info"] for row in rows),
        }
    return {
        "status": "PASS", "rulesLibrary": f"chess {chess.__version__}",
        "games": len(games), "distinctPairedStarts": pairs, "legalProtocolMoves": index,
        "candidateWins": wins, "candidateLosses": losses, "draws": draws,
        "candidatePoints": wins + draws / 2,
        "candidateScorePercent": 100 * (wins + draws / 2) / len(games),
        "observations": observations,
        "interpretation": "Bounded smoke only, not Elo, acceptance or a general real-time guarantee. Info is last completed iteration, not necessarily final interrupted work.",
        "replyObservations": replies,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    output = args.directory / "independent-validation.json"
    try:
        result = validate_run(args.directory)
    except (ValueError, KeyError, IndexError, TypeError, OSError) as error:
        output.write_text(json.dumps({"status": "FAIL", "error": str(error)}, indent=2), encoding="utf-8")
        raise SystemExit(f"Independent validation failed: {error}")
    output.write_text(json.dumps(result, indent=2), encoding="utf-8")
    completion = load_json(args.directory / "completion.json")
    completion["independentValidation"] = "passed"
    (args.directory / "completion.json").write_text(json.dumps(completion, indent=2), encoding="utf-8")
    print(json.dumps({key: value for key, value in result.items() if key != "replyObservations"}, indent=2))


if __name__ == "__main__":
    main()
