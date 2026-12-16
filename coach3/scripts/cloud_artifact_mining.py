"""Read prior cloud reports only. Never launch an engine or modify inputs."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path, PurePosixPath
import statistics
import subprocess

LAST_TESTED_SOURCE = "620216d0b14b83e98c08e9fe742ebf6badc3bb13"
SMOKE_SOURCE = "eab389dd47082dbcc8c6b434115ae3adaf23a4ec"
CACHE_SOURCE = "9953db87d9d3dffba8733e5d1a3df09922aac02e"
CANDIDATE = "Candidate Coach3"
REFERENCE = "Reference Coach3"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def allowed_analysis_path(path):
    if not isinstance(path, str) or "\\" in path or ":" in path or any(ord(c) < 32 for c in path):
        return False
    parts = PurePosixPath(path).parts
    if str(PurePosixPath(path)) != path or not parts or any(part in {"..", ".", ".git", ".codex", ".agents"} for part in parts) or path.startswith("/"):
        return False
    if path in {
        ".github/workflows/coach3-checks.yml",
        "coach3/scripts/cloud_artifact_mining.py",
        "coach3/scripts/test_cloud_artifact_mining.py",
        "coach3/scripts/cloud_packed_analysis.py",
        "coach3/scripts/test_cloud_packed_analysis.py",
    }:
        return True
    return (
        path.startswith("coach3/") and path.endswith(".md")
        or path.startswith("coach3/evidence/") and path.endswith(".json")
    )


def assert_analysis_paths(paths):
    require(paths, "Analysis commit has no changes")
    require(all(allowed_analysis_path(path) for path in paths), "Analysis marker includes protected changes")


def guard_analysis_commit():
    require(os.environ.get("GITHUB_ACTIONS") == "true", "Cloud analysis requires GitHub Actions")
    require(os.environ.get("GITHUB_REF") == "refs/heads/codex/coach-3.0", "Wrong analysis branch")
    head = os.environ.get("GITHUB_SHA", "")
    require(len(head) == 40 and all(c in "0123456789abcdef" for c in head), "Invalid head SHA")
    root = Path(__file__).resolve().parents[2]

    def git(*args):
        return subprocess.run(
            ["git", *args], cwd=root, check=True, capture_output=True
        ).stdout

    require(git("rev-parse", "HEAD").decode().strip() == head, "Checkout/head mismatch")
    git("merge-base", "--is-ancestor", LAST_TESTED_SOURCE, head)
    # Disable rename detection so a protected deletion cannot hide behind a new doc name.
    data = git("diff", "--no-renames", "--name-only", "-z", LAST_TESTED_SOURCE, head, "--")
    paths = [item.decode("utf-8") for item in data.split(b"\0") if item]
    assert_analysis_paths(paths)
    return {"status": "PASS", "testedEngineSource": LAST_TESTED_SOURCE, "head": head,
            "changedPaths": paths, "engineBuildsSearchesGames": 0}


def unique_file(root, pattern):
    matches = list(root.glob(pattern))
    require(len(matches) == 1, f"Expected one {pattern}, got {len(matches)}")
    return matches[0]


def verify_manifest(path, source, experiment):
    manifest = read_json(path)
    require(manifest.get("sourceCommit") == source, "Archived source mismatch")
    require(manifest.get("experimentalFeature") == experiment, "Archived experiment mismatch")
    require(manifest.get("exactComparisons") == 992, "Archived exact gate mismatch")
    require(manifest.get("defaultFeatures") == [], "Archived defaults changed")
    require(manifest.get("normalizedBuildPath") is True, "Archived builds not normalized")
    require(manifest.get("timingEligible") is False, "Unexpected timing-acceptance metadata")
    require((path.parent / "status.txt").read_text(encoding="utf-8-sig").startswith("PASS:"), "Archived gate failed")
    return manifest


def read_profile(path, expected_rows):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        fields = reader.fieldnames
        require(fields and len(set(fields)) == len(fields), "Missing/duplicate profile headers")
        rows = list(reader)
    required = {"id", "depth", "nodes", "score", "bestmove", "pv", "eval_calls",
                "eval_computations", "eval_cache_hits", "eval_cache_misses", "eval_cache_bytes"}
    require(required <= set(fields), "Missing cache profile columns")
    require(len(rows) == expected_rows and len({row["id"] for row in rows}) == expected_rows, "Profile row count/IDs")
    require(all(row["id"] for row in rows), "Empty profile ID")
    require(all(None not in row and all(value is not None for value in row.values()) for row in rows), "Malformed TSV row")
    return fields, rows


def counter(row, name):
    text = row[name]
    require(text.isascii() and text.isdecimal(), f"Invalid profile counter: {name}")
    return int(text)


def cache_profiles(directory, expected_rows=20):
    reports = []
    memory = set()
    ignored = {"gen_ns", "eval_ns", "order_ns", "elapsed_ms",
               "eval_computations", "eval_cache_hits", "eval_cache_misses", "eval_cache_bytes"}
    for control, candidate in (("control", "candidate"), ("history-control", "history-candidate")):
        fields, before = read_profile(directory / f"{control}-profile.tsv", expected_rows)
        other_fields, after = read_profile(directory / f"{candidate}-profile.tsv", expected_rows)
        require(fields == other_fields, "Mismatched profile schemas")
        position_rows = []
        for a, b in zip(before, after):
            require(all(a[field] == b[field] for field in fields if field not in ignored), "Non-target profile change")
            requests = counter(a, "eval_calls")
            require(counter(a, "eval_computations") == requests, "Control computation mismatch")
            require(sum(counter(a, key) for key in ("eval_cache_hits", "eval_cache_misses", "eval_cache_bytes")) == 0,
                    "Disabled cache recorded activity/memory")
            fresh, hits = counter(b, "eval_computations"), counter(b, "eval_cache_hits")
            require(fresh + hits == requests and counter(b, "eval_cache_misses") == fresh, "Cache partition mismatch")
            size = counter(b, "eval_cache_bytes")
            require(0 < size <= 1048576 and size % 8192 == 0, "Unexpected cache allocation")
            memory.add(size)
            position_rows.append({
                "id": b["id"], "requests": requests, "computations": fresh,
                "hits": hits, "misses": fresh, "cacheBytes": size,
                "hitPercent": 100 * hits / requests if requests else None,
            })
        totals = {name: sum(row[name] for row in position_rows) for name in ("requests", "computations", "hits", "misses")}
        reports.append({"control": control, "candidate": candidate, "totals": totals, "positions": position_rows})
    require(len(memory) == 1, "Cache allocation changed between positions/contexts")
    size = memory.pop()
    return {"entries": 8192, "actualTableBytes": size, "actualEntryBytes": size // 8192,
            "comparisons": reports, "interpretation": "Profile costs only, not a speed or strength claim."}


def protocol_frames(path):
    import validate_cloud_smoke as validator

    boards, pending, frames = {}, {}, []
    for text in path.read_text(encoding="utf-8-sig").splitlines():
        line = json.loads(text)["line"]
        match = validator.WIRE.fullmatch(line)
        if not match:
            continue
        _, direction, player, engine_id, command = match.groups()
        tokens = command.split()
        if not tokens:
            continue
        if direction == ">":
            if tokens[0] == "ucinewgame":
                boards.pop(engine_id, None)
            elif tokens[0] == "position":
                board = validator.position_command(command)
                boards[engine_id] = (command, board.fen(en_passant="legal"))
            elif tokens[0] == "go":
                require(engine_id in boards and engine_id not in pending, "Unpaired mining go")
                position, fen = boards[engine_id]
                pending[engine_id] = {"player": player.strip(), "positionCommand": position,
                                      "fen": fen, "iterations": []}
        elif tokens[0] == "info" and engine_id in pending and tokens[1:2] != ["string"]:
            if "depth" not in tokens or "score" not in tokens:
                continue
            depth = int(tokens[tokens.index("depth") + 1])
            index = tokens.index("score")
            kind, value = tokens[index + 1:index + 3]
            require(depth > 0 and kind in {"cp", "mate"}, "Malformed scored root iteration")
            rows = pending[engine_id]["iterations"]
            require(not rows or depth > rows[-1]["depth"], "Non-increasing completed root depth")
            pv = tokens[tokens.index("pv") + 1:] if "pv" in tokens else []
            rows.append({"depth": depth, "kind": kind, "value": int(value),
                         "bound": "lowerbound" in tokens or "upperbound" in tokens,
                         "first": pv[0] if pv else None})
        elif tokens[0] == "bestmove":
            require(engine_id in pending, "Unpaired mining bestmove")
            frame = pending.pop(engine_id)
            frame["bestmove"] = tokens[1]
            rows = frame["iterations"]
            if rows and not rows[-1]["bound"] and rows[-1]["first"]:
                require(rows[-1]["first"] == frame["bestmove"], "Completed PV/bestmove mismatch")
            frames.append(frame)
    require(not pending and frames, "Incomplete/empty root trace")
    return frames


def percentile(values, percent):
    if not values:
        return None
    values = sorted(values)
    return values[math.ceil(percent * len(values) / 100) - 1]


def root_stability(frames):
    reports = []
    for player in (REFERENCE, CANDIDATE):
        selected = [frame for frame in frames if frame["player"] == player]
        for scope, minimum_depth in (("all-depths", 1), ("depth5plus", 5)):
            deltas = []
            gaps = bounds = mates = changed = missing = transitions = 0
            for frame in selected:
                for previous, current in zip(frame["iterations"], frame["iterations"][1:]):
                    if current["depth"] < minimum_depth:
                        continue
                    transitions += 1
                    if current["depth"] != previous["depth"] + 1:
                        gaps += 1
                    elif current["bound"] or previous["bound"]:
                        bounds += 1
                    elif current["kind"] != "cp" or previous["kind"] != "cp":
                        mates += 1
                    else:
                        deltas.append(abs(current["value"] - previous["value"]))
                        if previous["first"] is None or current["first"] is None:
                            missing += 1
                        else:
                            changed += int(previous["first"] != current["first"])
            require(transitions == len(deltas) + gaps + bounds + mates, "Root transition partition mismatch")
            reports.append({
                "player": player, "scope": scope, "searches": len(selected),
                "transitions": transitions, "exactCpTransitions": len(deltas),
                "gapTransitions": gaps, "boundTransitions": bounds, "mateTransitions": mates,
                "medianAbsCpChange": statistics.median(deltas) if deltas else None,
                "p90AbsCpChange": percentile(deltas, 90), "p95AbsCpChange": percentile(deltas, 95),
                "bands": [{"cp": band, "wouldEscape": sum(delta >= band for delta in deltas),
                           "escapePercent": 100 * sum(delta >= band for delta in deltas) / len(deltas) if deltas else None}
                          for band in (25, 50)],
                "rootPvFirstMoveChanges": changed, "cpTransitionsMissingPv": missing,
            })
    return reports


def clean_loss_positions(games, frames):
    import chess
    import validate_cloud_smoke as validator

    index = 0
    examples = []
    for number, game in enumerate(games, 1):
        result = game.headers["Result"]
        winner = game.headers["White"] if result == "1-0" else game.headers["Black"]
        lost = result != "1/2-1/2" and winner != CANDIDATE
        previous_own = None
        for ply, _ in enumerate(game.mainline_moves(), 1):
            require(index < len(frames), "Missing mining frame")
            frame = frames[index]
            index += 1
            if frame["player"] != CANDIDATE:
                continue
            current = frame["iterations"][-1] if frame["iterations"] else None
            if lost and previous_own and current and ply >= 16:
                old_frame, previous = previous_own
                eligible = (
                    previous is not None and previous["kind"] == current["kind"] == "cp"
                    and not previous["bound"] and not current["bound"]
                    and min(previous["depth"], current["depth"]) >= 5
                    and max(abs(previous["value"]), abs(current["value"])) <= 1000
                )
                if eligible and previous["value"] - current["value"] >= 100:
                    board = chess.Board(frame["fen"])
                    examples.append({
                        "game": number, "gamePly": ply,
                        "candidateColor": "white" if game.headers["White"] == CANDIDATE else "black",
                        "previousOwnCp": previous["value"], "currentOwnCp": current["value"],
                        "dropCp": previous["value"] - current["value"],
                        "previousDepth": previous["depth"], "currentDepth": current["depth"],
                        "previousOwnMove": old_frame["bestmove"], "playedMove": frame["bestmove"],
                        "fen": frame["fen"], "canonical": validator.fen_key(board),
                        "positionCommand": frame["positionCommand"],
                        "pieces": board.occupied.bit_count(),
                    })
            previous_own = (frame, current)
    require(index == len(frames), "Extra mining frames")
    selected, seen_games, seen_positions = [], set(), set()
    for example in sorted(examples, key=lambda row: (-row["dropCp"], row["game"], row["gamePly"])):
        if example["game"] in seen_games or example["canonical"] in seen_positions:
            continue
        selected.append(example)
        seen_games.add(example["game"])
        seen_positions.add(example["canonical"])
        if len(selected) == 10:
            break
    return {"eligibleDrops": len(examples), "selected": selected,
            "interpretation": "Older engine's own eval drops in losses, not an oracle error, tied-move claim or demonstrated improvement."}


def smoke_mining(directory, pairs=16, max_moves=100):
    import chess.pgn
    import validate_cloud_smoke as validator

    validation = validator.validate_run(directory, pairs=pairs, max_moves=max_moves)
    frames = protocol_frames(directory / "protocol.jsonl")
    replies = validation["replyObservations"]
    require(len(frames) == len(replies), "Mining/validated reply count mismatch")
    for frame, reply in zip(frames, replies):
        require((frame["player"], frame["fen"], frame["bestmove"]) ==
                (reply["player"], reply["fen"], reply["uci"]), "Mining/validated frame mismatch")
    games = []
    with (directory / "match.pgn").open(encoding="utf-8-sig") as stream:
        while (game := chess.pgn.read_game(stream)) is not None:
            games.append(game)
    return {
        "validation": {key: value for key, value in validation.items() if key != "replyObservations"},
        "rootStability": root_stability(frames),
        "cleanLosses": clean_loss_positions(games, frames),
        "interpretation": "Fixed25/50cp retry exposure is descriptive, not aspiration savings, optimality, near ties or current strength.",
    }


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="mode", required=True)
    sub.add_parser("guard")
    analyze = sub.add_parser("analyze")
    analyze.add_argument("--smoke", type=Path, required=True)
    analyze.add_argument("--cache", type=Path, required=True)
    analyze.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    guard = guard_analysis_commit()
    if args.mode == "guard":
        print(json.dumps(guard, indent=2))
        return
    args.output.mkdir(parents=True, exist_ok=False)
    smoke_manifest_path = unique_file(args.smoke, "**/throughput-cloud/manifest.json")
    cache_manifest_path = unique_file(args.cache, "**/throughput-cloud/manifest.json")
    smoke_dir = unique_file(args.smoke, "**/cloud-smoke/config.json").parent
    smoke_manifest = verify_manifest(smoke_manifest_path, SMOKE_SOURCE, "q-legal-probe")
    cache_manifest = verify_manifest(cache_manifest_path, CACHE_SOURCE, "static-eval-cache")
    provenance = read_json(smoke_dir / "provenance.json")
    require(provenance.get("sourceCommit") == SMOKE_SOURCE, "Smoke provenance mismatch")
    control = ["q-tactical-ordering", "eval-tables", "q-legal-probe", "q-batch-filter"]
    require(cache_manifest.get("controlFeatures") == control, "Cache control lineage mismatch")
    require(cache_manifest.get("candidateFeatures") == control + ["static-eval-cache"], "Cache treatment lineage mismatch")
    input_files = [smoke_manifest_path, cache_manifest_path, smoke_dir / "provenance.json",
                   smoke_dir / "config.json", smoke_dir / "match.pgn", smoke_dir / "protocol.jsonl"]
    input_files += [cache_manifest_path.parent / f"{variant}-profile.tsv"
                    for variant in ("control", "candidate", "history-control", "history-candidate")]
    hashes = {str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in input_files}
    report = {
        "status": "PASS", "guard": guard,
        "lineage": {
            "smoke": {"run": 49710474278, "artifact": 16959864559, "source": SMOKE_SOURCE,
                      "referenceFeatures": smoke_manifest["historyControlFeatures"],
                      "candidateFeatures": smoke_manifest["historyCandidateFeatures"]},
            "cache": {"run": 49730284642, "artifact": 16967759775, "source": CACHE_SOURCE},
        },
        "inputSha256": hashes,
        "cacheProfiles": cache_profiles(cache_manifest_path.parent),
        "smokeMining": smoke_mining(smoke_dir),
        "engineBuildsSearchesGames": 0,
    }
    require(all(hashlib.sha256(path.read_bytes()).hexdigest() == hashes[str(path)] for path in input_files),
            "Mining modified its inputs")
    text = json.dumps(report, indent=2, allow_nan=False)
    (args.output / "report.json").write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
