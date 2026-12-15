"""Validate a serial CuteChess debug transcript against its legal PGN games.

Analysis-only dependency: python-chess. Does not launch engines or change inputs.
"""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import statistics

import chess.pgn


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def response_stats(rows, margin):
    times = sorted(row["native_elapsed_ms"] for row in rows)
    return {
        "replies": len(times), "min_ms": times[0],
        "median_ms": statistics.median(times),
        "p95_ms": times[(95 * len(times) + 99) // 100 - 1],
        "p99_ms": times[(99 * len(times) + 99) // 100 - 1],
        "max_ms": times[-1],
        "beyond_requested": sum(row["native_elapsed_ms"] > row["requested_ms"] for row in rows),
        "beyond_match_allowance": sum(row["native_elapsed_ms"] > row["requested_ms"] + margin for row in rows),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    config = read_json(args.run / "config.json")
    completion = read_json(args.run / "completion.json")
    if config["concurrency"] != 1 or not config["debugProtocol"]:
        raise ValueError("Requires serial games and debug protocol capture")
    if completion["exitCode"] != 0 or completion["artifactValidation"] != "passed":
        raise ValueError("Match did not complete with validated artifacts")
    for role in ("reference", "candidate"):
        digest = hashlib.sha256(Path(config[role]).read_bytes()).hexdigest()
        if digest.lower() != config[role + "Sha256"].lower():
            raise ValueError("Played binary changed: " + role)
    games = []
    with (args.run / "match.pgn").open(encoding="utf-8-sig") as stream:
        while (game := chess.pgn.read_game(stream)) is not None:
            if game.errors or game.headers.get("Result") not in ("1-0", "0-1", "1/2-1/2"):
                raise ValueError("Illegal or unfinished PGN")
            games.append(game)
    if len(games) != config["games"] or len(games) != 2 * config["pairs"]:
        raise ValueError("Wrong game count")
    expected = {}
    points = []
    openings = defaultdict(list)
    colors = defaultdict(list)
    terminations = Counter()
    protocol_terminations = Counter()
    names = {"reference": "Reference Coach3", "candidate": "Candidate Coach3"}
    for index, game in enumerate(games, 1):
        board = game.board()
        initial = board.fen()
        if index % 2 == 0:
            previous = games[index - 2]
            if initial != previous.board().fen() or any(
                game.headers[color] != previous.headers[other]
                for color, other in (("White", "Black"), ("Black", "White"))
            ):
                raise ValueError("Unpaired opening/colors")
        moves = []
        for move in game.mainline_moves():
            who = game.headers["White" if board.turn else "Black"]
            if who not in names.values() or move not in board.legal_moves:
                raise ValueError("Invalid player/move")
            moves.append((who, move.uci()))
            board.push(move)
        expected[index] = moves
        result = game.headers["Result"]
        white_points = {"1-0": 1, "0-1": 0, "1/2-1/2": 0.5}[result]
        candidate_white = game.headers["White"] == names["candidate"]
        score = white_points if candidate_white else 1 - white_points
        points.append(score)
        openings[initial].append(score)
        colors["white" if candidate_white else "black"].append(score)
        terminations[game.headers.get("Termination", "unspecified")] += 1

    frame = re.compile(r"^(\d+) ([<>])(.+?\(\d+\)): (.*)$")
    pending = {}
    replies = []
    seen_games = []
    finished = []
    consumed = Counter()
    active = None
    previous_host = -1
    with (args.run / "protocol.jsonl").open(encoding="utf-8-sig") as stream:
        for raw in stream:
            record = json.loads(raw)
            host = record["elapsedMs"]
            if host < previous_host:
                raise ValueError("Non-monotonic host receipt time")
            previous_host = host
            line = record["line"]
            start = re.match(r"^Started game (\d+) of ", line)
            end = re.fullmatch(r"Finished game (\d+) \(.+\): (1-0|0-1|1/2-1/2) \{(.+)\}", line)
            if start:
                if active is not None or pending:
                    raise ValueError("Overlapping games/searches")
                active = int(start[1])
                seen_games.append(active)
            if end:
                if active != int(end[1]) or pending:
                    raise ValueError("Game ended with unresolved search")
                if end[2] != games[active - 1].headers["Result"]:
                    raise ValueError("Protocol/PGN result mismatch")
                protocol_terminations[end[3]] += 1
                finished.append(active)
                active = None
            match = frame.match(line)
            if not match:
                continue
            native, direction, engine, message = match.groups()
            if direction == ">" and message.startswith("go "):
                request = re.fullmatch(r"go movetime (\d+)", message)
                if not request or active is None or pending:
                    raise ValueError("Unexpected or overlapping go")
                pending[engine] = (int(native), host, int(request[1]), active)
            elif direction == "<" and message.startswith("bestmove "):
                if engine not in pending:
                    raise ValueError("Unmatched bestmove")
                native_start, host_start, requested, game_index = pending.pop(engine)
                who = engine.rsplit("(", 1)[0]
                best = message.split()[1]
                ply = consumed[game_index]
                if ply >= len(expected[game_index]) or expected[game_index][ply] != (who, best):
                    raise ValueError(f"PGN/protocol mismatch: game {game_index}, ply {ply + 1}")
                consumed[game_index] += 1
                elapsed = int(native) - native_start
                if elapsed < 0:
                    raise ValueError("Negative native duration")
                replies.append({"game": game_index, "ply": ply + 1, "player": who,
                                "bestmove": best, "requested_ms": requested,
                                "native_elapsed_ms": elapsed,
                                "host_receipt_elapsed_ms": host - host_start})
    sequence = list(range(1, len(games) + 1))
    if pending or active is not None or seen_games != sequence or finished != sequence:
        raise ValueError("Incomplete game/search transcript")
    if any(consumed[number] != len(moves) for number, moves in expected.items()):
        raise ValueError("Incomplete PGN/protocol correspondence")
    pair_points = Counter(points[i] + points[i + 1] for i in range(0, len(points), 2))
    summary = {
        "state": "PASS", "games": len(games), "unique_openings": len(openings),
        "candidate_wins": points.count(1), "candidate_losses": points.count(0),
        "draws": points.count(0.5), "candidate_points": sum(points),
        "candidate_score_percent": 100 * sum(points) / len(points),
        "candidate_by_color": {color: {"games": len(values), "points": sum(values),
                                        "score_percent": 100 * sum(values) / len(values)}
                               for color, values in colors.items()},
        "candidate_pair_points_distribution": dict(sorted(pair_points.items())),
        "terminations": dict(protocol_terminations),
        "pgn_termination_tags": dict(terminations),
        "matched_legal_replies": len(replies),
        "response_times": {role: response_stats([row for row in replies if row["player"] == name], config["timeMarginMs"])
                           for role, name in names.items()},
        "by_opening": [{"fen": fen, "games": len(values), "candidate_points": sum(values)}
                       for fen, values in openings.items()],
        "limits": "Native durations are CuteChess go-send to bestmove-receive deltas, not CPU times. Host receipt deltas may be buffered. Repeated opening pairs are not independent evidence; this sample cannot establish reliability or Elo.",
    }
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    with (args.output / "replies.jsonl").open("w", encoding="utf-8") as stream:
        for row in replies:
            stream.write(json.dumps(row) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
