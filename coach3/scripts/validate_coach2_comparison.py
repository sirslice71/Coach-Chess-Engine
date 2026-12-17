"""Independent validation of the paired Coach2-versus-Coach3 comparison.

Uses the external chess 1.11.2 rules library. It replays every position the
manager sent, checks every engine reply, the fixed clock settings and the
engine options, then checks the PGN against the held-out openings with paired
colors and summarizes the result. Any failure means no result is reported.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import math
import re
from decimal import Decimal
from pathlib import Path

import chess
import chess.pgn

COACH2 = "Coach2"
COACH3 = "Coach3"
PLAYERS = {COACH2, COACH3}
INITIAL_MS = 8000
INCREMENT_MS = 80
HASH_MB = "256"
# Debug timestamps include pipe latency; the manager itself forfeits any real overrun.
TRANSCRIPT_SLACK_MS = 10
WIRE = re.compile(r"^(\d+)\s+([<>])(.+)\((\d+)\):\s*(.*)$")
BAD = re.compile(
    r"\bwarning\b|\berror\b|\bstalled\b|\bdisconnect|\bcrash|\bforfeit\b|loses on time|"
    r"\billegal\b|\babandon|rejected|unsupported|invalid FEN",
    re.IGNORECASE,
)
RESULTS = {"1-0", "0-1", "1/2-1/2"}


def clock_ms(text: str, positive: bool = False) -> int:
    value = Decimal(text) * 1000
    require(value.is_finite() and value >= (1 if positive else 0) and value == value.to_integral_value(), "Invalid clock milliseconds")
    return int(value)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest().upper()


def key(board: chess.Board) -> str:
    return " ".join(board.fen(en_passant="legal").split()[:4])


def push_legal(board: chess.Board, text: str) -> chess.Move:
    move = chess.Move.from_uci(text)
    require(move in board.legal_moves, f"Illegal or null move {text}")
    board.push(move)
    return move


def position_command(command: str) -> chess.Board:
    tokens = command.split()
    if tokens[1:2] == ["startpos"]:
        board, index = chess.Board(), 2
    else:
        require(len(tokens) >= 8 and tokens[1] == "fen", "Malformed position command")
        board, index = chess.Board(" ".join(tokens[2:8])), 8
    require(board.is_valid(), "Invalid protocol position")
    if index < len(tokens):
        require(tokens[index] == "moves", "Unexpected position tokens")
        for text in tokens[index + 1:]:
            push_legal(board, text)
    return board


def go_clock(tokens: list[str], increment_ms: int = INCREMENT_MS) -> dict:
    require(len(tokens) == 9, f"Unexpected go command {' '.join(tokens)}")
    values = dict(zip(tokens[1::2], tokens[2::2]))
    require(set(values) == {"wtime", "btime", "winc", "binc"}, f"Unexpected go fields {' '.join(tokens)}")
    clock = {name: int(value) for name, value in values.items()}
    require(clock["winc"] == increment_ms and clock["binc"] == increment_ms, "Unexpected increment")
    require(0 < clock["wtime"] and 0 < clock["btime"], "Non-positive clock sent")
    return clock


def protocol(lines: list[str], increment_ms: int = INCREMENT_MS, initial_ms: int | None = None) -> dict:
    """Replay the manager's debug transcript; return per-engine search statistics."""
    pending, boards, options = {}, {}, {}
    stats = {name: {"searches": 0, "usedMs": 0, "maxFractionOfClock": 0.0, "depths": []} for name in PLAYERS}
    last_tick = -1
    first_search = set()
    for number, line in enumerate(lines, 1):
        require(not BAD.search(line), f"Manager or engine failure at line {number}: {line}")
        match = WIRE.fullmatch(line)
        if not match:
            continue
        tick, direction, player, engine_id, command = match.groups()
        tick, player = int(tick), player.strip()
        require(tick >= last_tick, "Manager timestamps moved backwards")
        last_tick = tick
        require(player in PLAYERS, f"Unexpected engine {player}")
        tokens = command.split()
        if not tokens:
            continue
        seen = options.setdefault(engine_id, {"player": player})
        require(seen["player"] == player, "Engine id changed owner")
        if direction == ">":
            if tokens[0] == "setoption":
                require(len(tokens) == 5 and tokens[1] == "name" and tokens[3] == "value", "Malformed setoption")
                seen[tokens[2]] = tokens[4]
            elif tokens[0] == "ucinewgame":
                require(engine_id not in pending, "New game while a search is pending")
                boards.pop(engine_id, None)
                first_search.add(engine_id)
            elif tokens[0] == "position":
                require(engine_id not in pending, "Position changed while a search is pending")
                boards[engine_id] = position_command(command)
            elif tokens[0] == "go":
                require(engine_id in boards and engine_id not in pending, "Unpaired go command")
                require(seen.get("Hash") == HASH_MB, f"{player} searched without Hash {HASH_MB}")
                if player == COACH2:
                    require(seen.get("OpeningVariety") == "false", "Coach2 searched with OpeningVariety on")
                else:
                    require("OpeningVariety" not in seen, "Coach3 was sent a Coach2-only option")
                clock = go_clock(tokens, increment_ms)
                board = boards[engine_id]
                own = clock["wtime"] if board.turn == chess.WHITE else clock["btime"]
                if initial_ms is not None and engine_id in first_search:
                    # CuteChess1.5.1 initializes a Fischer clock with base plus one increment.
                    require(own == initial_ms + increment_ms, "Wrong initial clock")
                first_search.discard(engine_id)
                pending[engine_id] = {"board": board.copy(), "start": tick, "own": own, "depth": None}
        else:
            if tokens[0] == "info" and engine_id in pending and tokens[1:2] != ["string"]:
                state = pending[engine_id]
                if "depth" in tokens:
                    state["depth"] = int(tokens[tokens.index("depth") + 1])
                if "pv" in tokens:
                    board = state["board"].copy(stack=False)
                    for text in tokens[tokens.index("pv") + 1:]:
                        push_legal(board, text)
            elif tokens[0] == "bestmove":
                require(engine_id in pending, "Unsolicited bestmove")
                state = pending.pop(engine_id)
                require(len(tokens) == 2, "Unexpected bestmove suffix")
                require(tokens[1] != "0000", "No-move reply in a playable position")
                push_legal(state["board"], tokens[1])
                used = tick - state["start"]
                require(used <= state["own"] + TRANSCRIPT_SLACK_MS,
                        f"{player} used {used} ms with {state['own']} ms left")
                row = stats[player]
                row["searches"] += 1
                row["usedMs"] += used
                row["maxFractionOfClock"] = max(row["maxFractionOfClock"], used / state["own"])
                if state["depth"] is not None:
                    row["depths"].append(state["depth"])
    require(not pending, "Missing bestmove responses")
    for name, row in stats.items():
        require(row["searches"] > 0, f"No completed {name} searches")
        depths = row.pop("depths")
        row["meanDepth"] = round(sum(depths) / len(depths), 3) if depths else None
        row["meanUsedMs"] = round(row["usedMs"] / row["searches"], 3)
        row["maxFractionOfClock"] = round(row["maxFractionOfClock"], 4)
    return stats


def read_epd(text: str) -> list[str]:
    starts = [" ".join(line.split()[:4]) for line in text.splitlines() if line.strip()]
    require(starts and len(set(starts)) == len(starts), "Opening file must hold distinct starts")
    return starts


def games(pgn_text: str, starts: list[str], max_moves: int) -> dict:
    stream = io.StringIO(pgn_text)
    parsed = []
    while (game := chess.pgn.read_game(stream)) is not None:
        require(not game.errors, f"PGN parse errors in game {len(parsed) + 1}")
        parsed.append(game)
    require(len(parsed) == 2 * len(starts), f"Expected {2 * len(starts)} games, found {len(parsed)}")
    tally = {"wins": 0, "draws": 0, "losses": 0}
    pairs = []
    for index, start in enumerate(starts):
        pair = parsed[2 * index:2 * index + 2]
        colors = [(g.headers.get("White"), g.headers.get("Black")) for g in pair]
        require(set(colors) == {(COACH2, COACH3), (COACH3, COACH2)}, f"Pair {index + 1} does not swap colors")
        points = 0.0
        for game in pair:
            require(game.headers.get("FEN") and key(chess.Board(game.headers["FEN"])) == start,
                    f"Pair {index + 1} did not start from its held-out position")
            result = game.headers.get("Result")
            require(result in RESULTS, f"Unfinished game in pair {index + 1}")
            board = game.board()
            plies = 0
            for move in game.mainline_moves():
                require(move in board.legal_moves, f"Illegal PGN move in pair {index + 1}")
                board.push(move)
                plies += 1
            require(plies <= 2 * max_moves, f"Game in pair {index + 1} ran past the move cap")
            # No resignation adjudication is configured, so a decisive game must end in mate.
            if result != "1/2-1/2":
                require(board.is_checkmate(), f"Decisive game in pair {index + 1} did not end in mate")
                require(result == ("0-1" if board.turn == chess.WHITE else "1-0"), "Result does not match mate")
            white = game.headers["White"]
            if result == "1/2-1/2":
                tally["draws"] += 1
                points += 0.5
            elif (result == "1-0") == (white == COACH3):
                tally["wins"] += 1
                points += 1
            else:
                tally["losses"] += 1
        pairs.append(points)
    return {"games": len(parsed), "coach3": tally, "pairPoints": pairs}


def summarize(result: dict) -> dict:
    pairs = result["pairPoints"]
    n = len(pairs)
    score = sum(pairs) / (2 * n)
    mean = sum(p / 2 for p in pairs) / n
    variance = sum((p / 2 - mean) ** 2 for p in pairs) / (n - 1) if n > 1 else 0.0
    half = 1.96 * math.sqrt(variance / n)

    def elo(value: float):
        if value <= 0 or value >= 1:
            return None
        return round(-400 * math.log10(1 / value - 1), 1)

    low, high = max(score - half, 0.0), min(score + half, 1.0)
    return {
        "coach3Score": round(score, 4),
        "coach3PairScoreInterval95": [round(low, 4), round(high, 4)],
        "coach3EloEstimate": elo(score),
        "coach3EloInterval95": [elo(low), elo(high)],
        "pairOutcomes": {str(points): pairs.count(points) for points in (0.0, 0.5, 1.0, 1.5, 2.0)},
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("directory")
    parser.add_argument("--max-moves", type=int, default=150)
    parser.add_argument("--base-seconds", default="8")
    parser.add_argument("--increment-seconds", default="0.08")
    parser.add_argument("--games", type=int, default=48)
    args = parser.parse_args()
    base_ms = clock_ms(args.base_seconds, positive=True)
    increment_ms = clock_ms(args.increment_seconds)
    require(args.games >= 2 and args.games % 2 == 0, "Games must be positive pairs")
    directory = Path(args.directory)
    starts = read_epd((directory / "openings.epd").read_text(encoding="ascii"))
    lines = [json.loads(row)["line"] for row in (directory / "protocol.jsonl").read_text(encoding="utf-8-sig").splitlines() if row.strip()]
    require(len(starts) * 2 == args.games, "Wrong requested game count")
    config = json.loads((directory / "config.json").read_text(encoding="utf-8-sig"))
    parts = config["timeControl"].split("+")
    require(len(parts) == 2 and clock_ms(parts[0], positive=True) == base_ms and clock_ms(parts[1]) == increment_ms, "Config clock mismatch")
    require(config["games"] == args.games and config["pairs"] * 2 == args.games and config["hashMb"] == 256 and config["timeMarginMs"] == 0 and config["concurrency"] == 1, "Config settings mismatch")
    report = {"status": "PASS", "engines": protocol(lines, increment_ms, base_ms)}
    report.update(games((directory / "match.pgn").read_text(encoding="utf-8-sig"), starts, args.max_moves))
    report["summary"] = summarize(report)
    report["hashes"] = {name: digest(directory / name) for name in ("openings.epd", "protocol.jsonl", "match.pgn")}
    report["interpretation"] = (f"Bounded {args.games}-game paired comparison under one fixed clock; not acceptance, promotion or a "
                                "precise Elo. See COACH2-COMPARISON-PLAN.md.")
    (directory / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: report[k] for k in ("status", "games", "coach3", "summary")}, indent=2))


if __name__ == "__main__":
    main()
