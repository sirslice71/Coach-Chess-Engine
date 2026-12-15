"""Inspect a completed controlled PGN and time owned native UCI processes.

Analysis-only dependency: python-chess. No engine source or input match is changed.
"""

import argparse
import hashlib
import json
import queue
import statistics
import subprocess
import threading
import time
from pathlib import Path

import chess
import chess.pgn


class Uci:
    def __init__(self, executable, stderr_path, hash_mb):
        self.stderr = stderr_path.open("w", encoding="utf-8")
        self.process = subprocess.Popen(
            [str(executable)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=self.stderr, text=True, bufsize=1,
            creationflags=(getattr(subprocess, "CREATE_NO_WINDOW", 0)
                           | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0)),
        )
        self.lines = queue.Queue()
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()
        try:
            self.send("uci")
            self.until("uciok")
            self.send(f"setoption name Hash value {hash_mb}")
            self.send("setoption name Threads value 1")
            self.ready()
        except BaseException:
            self.close()
            raise

    def read(self):
        for line in self.process.stdout:
            self.lines.put((time.perf_counter_ns(), line.strip()))
        self.lines.put((time.perf_counter_ns(), None))

    def send(self, text):
        self.process.stdin.write(text + "\n")
        self.process.stdin.flush()

    def until(self, target, timeout=10):
        deadline = time.perf_counter() + timeout
        rows = []
        while True:
            stamp, line = self.lines.get(timeout=max(0.001, deadline-time.perf_counter()))
            if line is None:
                raise RuntimeError("Engine stdout closed before " + target)
            rows.append(line)
            if line.startswith(("info string position rejected", "info string go rejected",
                                "info string search worker failed")):
                raise RuntimeError(line)
            if line == target or line.startswith(target + " "):
                return stamp, rows
            if len(rows) > 10000 or time.perf_counter() >= deadline:
                raise TimeoutError("Waiting for " + target)

    def ready(self):
        self.send("isready")
        self.until("readyok")

    def reset(self, overhead):
        self.send("ucinewgame")
        self.send(f"setoption name Move Overhead value {overhead}")
        self.ready()

    def probe(self, command, board, movetime):
        self.send(command)
        self.ready()
        started = time.perf_counter_ns()
        self.send(f"go movetime {movetime}")
        ended, lines = self.until("bestmove")
        best = lines[-1].split()[1]
        if chess.Move.from_uci(best) not in board.legal_moves:
            raise RuntimeError("Illegal bestmove: " + best)
        info = next((line for line in reversed(lines) if line.startswith("info depth ")), "")
        tokens = info.split()
        def field(name):
            return tokens[tokens.index(name)+1] if name in tokens else None
        return {
            "go_to_bestmove_ms": (ended-started)/1_000_000,
            "bestmove": best, "completed_depth": field("depth"),
            "last_completed_info_time_ms": field("time"),
            "last_completed_info": info,
        }

    def close(self):
        try:
            if self.process.poll() is None:
                try:
                    self.send("quit")
                    self.process.wait(timeout=2)
                except (OSError, subprocess.TimeoutExpired):
                    self.process.kill()
                    self.process.wait(timeout=2)
        finally:
            if self.process.stdin:
                self.process.stdin.close()
            self.reader.join(timeout=1)
            if self.process.stdout:
                self.process.stdout.close()
            self.stderr.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cold-trials", type=int, default=6)
    parser.add_argument("--warm-trials", type=int, default=4)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--candidate", type=Path)
    args = parser.parse_args()
    if not (1 <= args.cold_trials <= 20 and 1 <= args.warm_trials <= 20):
        raise ValueError("Trial counts must be 1..20")
    if bool(args.reference) != bool(args.candidate):
        raise ValueError("Replacement engines require both --reference and --candidate")
    args.output.mkdir(parents=True, exist_ok=False)
    config = json.loads((args.run / "config.json").read_text(encoding="utf-8-sig"))
    games = []
    with (args.run / "match.pgn").open(encoding="utf-8-sig") as stream:
        while (game := chess.pgn.read_game(stream)) is not None:
            if game.errors:
                raise ValueError(f"Illegal/unparsed PGN: {game.errors}")
            games.append(game)
    if len(games) != config["games"]:
        raise ValueError("Expected a completed match")
    losses = []
    for number, game in enumerate(games, 1):
        if game.headers.get("Termination") != "time forfeit":
            continue
        nodes = list(game.mainline())
        board = game.end().board()
        previous = next(node.parent for node in reversed(nodes)
                        if node.parent.board().turn == board.turn)
        initial = game.board().fen()
        def command(node):
            moves = " ".join(move.uci() for move in node.board().move_stack)
            return f"position fen {initial}" + (" moves " + moves if moves else "")
        losses.append({
            "game": number, "headers": dict(game.headers), "ply": len(nodes),
            "fen": board.fen(), "position_command": command(game.end()),
            "warm_prefix_fen": previous.board().fen(),
            "warm_prefix_command": command(previous),
            "last_comment": nodes[-1].comment,
        })
    if len(losses) != 1:
        raise ValueError(f"This focused audit expects one forfeit, got {len(losses)}")
    fixture = losses[0]
    (args.output / "forfeit-position.json").write_text(json.dumps(fixture, indent=2)+"\n")
    movetime = round(config["fixedSecondsPerMove"] * 1000)
    margin = config["timeMarginMs"]
    target = chess.Board(fixture["fen"])
    prefix = chess.Board(fixture["warm_prefix_fen"])
    engines = {}
    samples = []
    identities = {}
    try:
        for role in ("reference", "candidate"):
            original = Path(config[role])
            original_digest = hashlib.sha256(original.read_bytes()).hexdigest()
            if original_digest.lower() != config[role+"Sha256"].lower():
                raise ValueError("Executable hash differs from the played match")
            executable = (getattr(args, role) or original).resolve()
            digest = hashlib.sha256(executable.read_bytes()).hexdigest()
            identities[role] = {"path": str(executable), "sha256": digest,
                                "played_sha256": original_digest,
                                "replacement": executable != original.resolve()}
            engines[role] = Uci(executable, args.output/(role+".stderr.log"), config["hashMb"])
        (args.output / "inputs.json").write_text(json.dumps(identities, indent=2)+"\n")
        with (args.output / "samples.jsonl").open("w", encoding="utf-8") as log:
            for mode, trials, overhead in (("overhead-0-cold", 2, 0),
                                            ("cold", args.cold_trials, 25),
                                            ("warm-prefix", args.warm_trials, 25),
                                            ("overhead-150-cold", 2, 150)):
                for trial in range(trials):
                    roles = ("reference", "candidate") if trial % 2 == 0 else ("candidate", "reference")
                    for role in roles:
                        engine = engines[role]
                        engine.reset(overhead)
                        seeded = None
                        if mode == "warm-prefix":
                            seeded = engine.probe(fixture["warm_prefix_command"], prefix, movetime)
                        row = engine.probe(fixture["position_command"], target, movetime)
                        row.update({"role": role, "mode": mode, "trial": trial,
                                    "overhead_ms": overhead, "requested_ms": movetime,
                                    "margin_ms": margin, "warm_prefix": seeded})
                        row["beyond_requested_plus_margin"] = row["go_to_bestmove_ms"] > movetime+margin
                        samples.append(row)
                        log.write(json.dumps(row)+"\n")
                        log.flush()
        groups = []
        for role in engines:
            for mode in ("overhead-0-cold", "cold", "warm-prefix", "overhead-150-cold"):
                rows = [row for row in samples if row["role"] == role and row["mode"] == mode]
                times = [row["go_to_bestmove_ms"] for row in rows]
                groups.append({"role": role, "mode": mode, "trials": len(rows),
                               "min_ms": min(times), "median_ms": statistics.median(times),
                               "max_ms": max(times),
                               "over_margin": sum(row["beyond_requested_plus_margin"] for row in rows)})
        summary = {"state": "COMPLETE", "position": fixture["fen"],
                   "requested_ms": movetime, "margin_ms": margin,
                   "engines": identities,
                   "groups": groups,
                   "limits": "Observed host stdin-to-stdout timing, including reader scheduling. Warm prefix approximates previous-turn TT state; not an exact replay of all earlier timed searches. No causal claim from failure to reproduce."}
        (args.output / "summary.json").write_text(json.dumps(summary, indent=2)+"\n")
        print(json.dumps(summary, indent=2))
    finally:
        for engine in engines.values():
            engine.close()


if __name__ == "__main__":
    main()
