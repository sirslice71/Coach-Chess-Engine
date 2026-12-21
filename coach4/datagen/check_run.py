"""Read-only dataset gate. Exit 0/PASS, or 1/first failure; no repair."""
import argparse
import csv
import hashlib
import itertools
import json
import math
import re
import sys
from pathlib import Path

import chess
import chess.pgn
from label_transforms import specification,value as label_value,chance as target_chance,mate_sign


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def latest(data):
    root = Path(data) / "selfplay"
    runs=[]
    for p in root.iterdir():
        if not p.is_dir() or not (p/"COMPLETE").is_file() or (p/"INCOMPLETE").exists():continue
        try:
            meta=json.loads((p/"metadata.json").read_text())
            state=json.loads((p/"checkpoint.json").read_text())
            counts=state["counts"]
            if meta.get("schema")!=3 or meta.get("score_units")!="wdl-logit-400-cap-1000-v1":continue
            if meta.get("relabelled_training_only"):continue
            if type(counts.get("games")) is not int or counts["games"]<=0:continue
            if type(counts.get("positions")) is not int or counts["positions"]<0:continue
        except (OSError,ValueError,KeyError,TypeError):continue
        runs.append(p)
    require(runs, f"No eligible schema 3 checkpointed run with finished games under {root}")
    return max(runs, key=lambda p:p.stat().st_mtime_ns)


def validate(folder, stockfish=None, allow_source_mates=False):
    folder = Path(folder).resolve()
    require((folder / "COMPLETE").is_file(), "COMPLETE marker missing")
    require(not (folder / "INCOMPLETE").exists(), "INCOMPLETE marker present")
    checkpoint_bytes = (folder / "checkpoint.json").read_bytes()
    checkpoint = json.loads(checkpoint_bytes)
    meta = json.loads((folder / "metadata.json").read_text())
    stats = json.loads((folder / "stats.json").read_text())
    scale=float(meta.get("policy",{}).get("label_scale",1.0))
    require(math.isfinite(scale) and 0.01<=scale<=100,"Invalid label scale")
    require(float(stats.get("label_scale",1.0))==scale,"Stats/metadata label-scale mismatch")
    require(meta["schema"] == 3, "Unsupported dataset schema")
    spec=specification(meta)
    if spec["mode"]!="wdl":
        require(stats.get("label_transform")==meta["label_transform"],"Stats/metadata transform mismatch")
        require(stats.get("score_units")==meta["score_units"],"Stats/metadata units mismatch")
    require(stats["complete"] is True, "stats.json does not say complete")
    for key in ("positions", "weighted_rows", "games", "resolved_games", "unresolved_games"):
        require(type(stats[key]) is int and stats[key] >= 0, f"Invalid stats count: {key}")
        require(stats[key] == checkpoint["counts"][key], f"Checkpoint/stat count mismatch: {key}")
    require(stats["resolved_games"] + stats["unresolved_games"] == stats["games"],
            "Resolved/unresolved game count mismatch")
    for key in ("net_sha256", "stockfish_sha256"):
        require(re.fullmatch(r"[0-9a-f]{64}", meta[key]) is not None, f"Invalid metadata SHA: {key}")
        require(stats[key] == meta[key], f"Stats/metadata SHA mismatch: {key}")
    require(digest(folder / "net.snapshot.bin") == meta["net_sha256"], "Net snapshot SHA mismatch")
    require(stats["stockfish_name"] == meta["stockfish_name"], "Stockfish name mismatch")
    require(re.match(r"^Stockfish 19(?:$| )", meta["stockfish_name"]) is not None, "Teacher is not Stockfish 19")
    if stockfish:
        teacher = Path(stockfish)
    elif stats.get("stockfish_path"):
        teacher = Path(stats["stockfish_path"])
    else:
        # Older completed runs predate stockfish_path in stats.json.
        matches = list((folder.parent.parent / "stockfish-19").rglob("*stockfish*.exe"))
        require(len(matches) == 1, "Cannot identify unique teacher; supply -Stockfish")
        teacher = matches[0]
    require(digest(teacher) == meta["stockfish_sha256"], "Teacher executable SHA mismatch")
    for identity in folder.glob("teacher-*.txt"):
        require(identity.read_text().strip() == meta["stockfish_name"], "Worker teacher name mismatch")
    names = ("positions-00.txt", "scores-00.tsv", "games-00.tsv", "zobrist.bin")
    for name, size in zip(names, checkpoint["lengths"], strict=True):
        require((folder / name).stat().st_size == size, f"Checkpoint byte length mismatch: {name}")
    games = {}
    with (folder / "games-00.tsv").open(newline="") as source:
        for row in csv.DictReader(source, delimiter="\t"):
            require(row["game_id"] not in games, "Duplicate game ID")
            require(0 <= int(row.get("random_plies",0)) <= 2, "Old random-ply policy")
            require(abs(int(row.get("start_stockfish_cp_white",0))) <= 150, "Unbalanced start")
            games[row["game_id"]] = row
    require(len(games) == stats["games"], "games.tsv count mismatch")
    histogram = [0] * 5
    unique = weighted = 0
    with (folder / "scores-00.tsv").open(newline="") as scores, (folder / "positions-00.txt").open() as positions:
        for row in csv.DictReader(scores, delimiter="\t"):
            require(row["game_id"] in games, "Score references missing game")
            row_filter=meta.get("row_filter")
            if row_filter:
                require(mate_sign(row) is None and abs(int(row["raw_stockfish_cp_white"]))<=row_filter["max_abs_raw"],"Row violates raw-cp filter")
            result = row["result_white"]
            require(result in ("0.0", "0.5", "1.0"), "Invalid score result")
            require(result == games[row["game_id"]]["result_white"], "Score/game result mismatch")
            sf, coach, weight = int(row["stockfish_cp_white"]), int(row["coach_cp_white"]), int(row["weight"])
            require(abs(sf) <= spec["cap"] and abs(coach) < 90000, "Score outside training limits")
            w,d,l=(int(row[k]) for k in ("sf_w","sf_d","sf_l"))
            require(min(w,d,l)>=0 and w+d+l==1000, "Invalid WDL counts")
            require(sf==label_value(row,spec), "Label transform/training value mismatch")
            mate=mate_sign(row)
            permit_mate=allow_source_mates or spec.get("mate_policy")=="cap"
            require((mate is not None and permit_mate) or abs(int(row["raw_stockfish_cp_white"]))<1000, "Sampling exceeded raw SF cutoff")
            chance=lambda cp:target_chance(cp,spec)
            delta=100*abs(chance(coach)-chance(sf))
            require(abs(float(row["disagreement_points"])-delta)<1e-7,"Disagreement points mismatch")
            cutoff=games[row["game_id"]].get("sampling_stop_ply","-")
            require(cutoff=="-" or int(row["ply"])<int(cutoff),"Sample after SF cutoff")
            expected_weight = 2 if meta["policy"]["weight_disagreement"] and delta > meta["policy"]["disagreement_wdl"] else 1
            require(weight == expected_weight, "Disagreement weight mismatch")
            histogram[next((i for i, cap in enumerate((5, 10, 20, 40)) if delta <= cap), 4)] += 1
            expected = row["fen"] + " | " + str(sf) + " | " + result
            for _ in range(weight):
                line = next(positions, None)
                require(line is not None, "positions.txt has too few rows")
                fields = line.rstrip("\r\n").split(" | ")
                require(len(fields) == 3, "Invalid positions.txt line format")
                require(re.fullmatch(r"-?\d+", fields[1]) is not None and fields[2] in ("0.0", "0.5", "1.0"),
                        "Invalid positions.txt score/result")
                require(chess.Board(fields[0]).is_valid(), "Invalid positions.txt FEN")
                require(line.rstrip("\r\n") == expected, "Training row differs from scores.tsv")
                weighted += 1
            unique += 1
        require(next(positions, None) is None, "positions.txt has extra rows")
    require(unique == stats["positions"], "Unique position count mismatch")
    require(weighted == stats["weighted_rows"], "Weighted row count mismatch")
    require((folder / "zobrist.bin").stat().st_size == unique * 8, "Zobrist row count mismatch")
    require(histogram == stats["histogram_points_0_5_5_10_10_20_20_40_40_100"], "Histogram mismatch")
    require(histogram == checkpoint["counts"]["histogram_points_0_5_5_10_10_20_20_40_40_100"], "Checkpoint histogram mismatch")
    require(stats.get("pgn_path"), "No shared PGN recorded; cannot verify games")
    found = set()
    with Path(stats["pgn_path"]).open(encoding="utf-8") as archive:
        while (game := chess.pgn.read_game(archive)) is not None:
            require(not game.errors, "Shared PGN parse error")
            if game.headers.get("DatasetId") != meta["dataset_id"]:
                continue
            game_id = game.headers.get("GameId")
            if game_id not in games:
                continue  # A recovered archive may include an uncommitted extra game.
            require(game_id not in found, "Duplicate dataset game in PGN")
            row = games[game_id]
            require([m.uci() for m in game.mainline_moves()] == row["moves"].split(), "PGN/game moves mismatch")
            require(game.headers.get("Result") == {"1.0": "1-0", "0.0": "0-1", "0.5": "1/2-1/2", "*": "*"}[row["result_white"]], "PGN/game result mismatch")
            for header, key in (("NetSHA256", "net_sha256"), ("StockfishSHA256", "stockfish_sha256"), ("Stockfish", "stockfish_name")):
                require(game.headers.get(header) == meta[key], f"PGN metadata mismatch: {header}")
            found.add(game_id)
    require(found == set(games), "Dataset games missing from shared PGN")
    require(checkpoint_bytes == (folder / "checkpoint.json").read_bytes(), "Dataset changed during validation")
    require((folder / "COMPLETE").is_file() and not (folder / "INCOMPLETE").exists(), "Dataset resumed during validation")
    return f"PASS: {folder}; games={len(games)} unique={unique} weighted={weighted}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", nargs="?")
    parser.add_argument("--latest", action="store_true")
    parser.add_argument("--data", default=r"G:\nnue-data")
    parser.add_argument("--stockfish")
    args = parser.parse_args()
    try:
        require(bool(args.folder) != args.latest, "Choose a run folder or -Latest")
        print(validate(latest(args.data) if args.latest else args.folder, args.stockfish))
        return 0
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
