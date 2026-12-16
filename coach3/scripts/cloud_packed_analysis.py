"""Revalidate and mine one fixed packed-ordering artifact. No engine launches."""
from __future__ import annotations

import argparse
import csv
from collections import Counter, defaultdict
import hashlib
import json
import math
from pathlib import Path
import statistics

import chess
import chess.pgn

import cloud_artifact_mining as mining
import validate_cloud_smoke as validator

SOURCE = "3ccb351991b07ccd541ae065619f070da81caf77"
RUN = 49771469756
ARTIFACT = 16988001328
FEATURES = [
    "q-tactical-ordering", "eval-tables", "q-legal-probe", "q-batch-filter",
    "q-source-mask", "pvs", "quiet-history", "movetime-overhead",
]
PRIOR_MINED = {
    "3Q2k1/1R3p2/4r1p1/5b1p/2P1nB1P/2q3P1/6BK/8 b - -",
    "1r3b1r/1p1knppp/2n5/pN1pP3/5PB1/4B3/PPP4P/3R1RK1 b - -",
    "8/3k3Q/b1p1nB2/b1p5/3p4/8/2P2K1P/r2B3R b - -",
    "8/1R4k1/8/R4B2/P4n1r/3P4/2r5/6K1 b - -",
    "r3k2r/1p3p2/p1n3p1/8/PP1pPB2/3K3q/1R4p1/R2Q4 w kq -",
    "3r3r/p2qb1R1/1k6/8/3P2P1/P4N1p/1PQ2P1P/4R1K1 b - -",
    "6k1/8/8/4pp2/3p4/3P2p1/8/5K2 w - -",
    "8/8/6k1/1p1r1p2/5P2/B1b5/4K3/8 w - -",
    "r4rk1/p4Rbp/6p1/2pQp3/8/2q1BNP1/P3nPBP/5R1K b - -",
    "2Rbk3/6p1/1n5r/1B1N1p1p/3P3P/6P1/1P1K1P2/8 b - -",
}
require = mining.require
read_json = mining.read_json


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        fields = reader.fieldnames
        require(fields and len(set(fields)) == len(fields), "Missing/duplicate TSV headers")
        result = list(reader)
    require(result and all(None not in row and all(value is not None for value in row.values())
                           for row in result), "Malformed/empty TSV")
    return fields, result


def integer(text):
    require(isinstance(text, str) and text.isascii() and text.isdecimal(), "Invalid counter")
    return int(text)


def validate_fingerprint(row, board):
    integer(row["depth"])
    integer(row["nodes"])
    tokens = row["score"].split()
    require(len(tokens) == 2 and tokens[0] in {"cp", "mate"}, "Invalid wire score")
    int(tokens[1])
    best, pv = row["bestmove"], row["pv"].split()
    if best == "0000":
        require(not any(board.legal_moves) and not pv, "Null move on live root")
        return
    move = board.parse_uci(best)
    require(move in board.legal_moves and pv and pv[0] == best, "Illegal or inconsistent bestmove")
    copy = board.copy(stack=False)
    for text in pv:
        validator.push_legal_uci(copy, text)


def gate_exact_corpora(directory):
    count = mined = folders = 0
    for path in sorted(directory.glob("*/fingerprints.tsv")):
        parent = path.parent
        fields, data = rows(path)
        require(set(fields) == {"repeat", "id", "role", "depth", "nodes", "score",
                                "bestmove", "pv", "elapsed_ms"}, "Unexpected fingerprint schema")
        _, corpus = rows(parent / "corpus.tsv")
        boards = {}
        for case in corpus:
            require(case["id"] not in boards, "Duplicate corpus ID")
            board = validator.position_command(case["command"])
            archived = chess.Board(case["final_fen"])
            require(board.fen(en_passant="legal") == archived.fen(en_passant="legal"),
                    "Corpus FEN/history mismatch")
            boards[case["id"]] = board
        groups = defaultdict(dict)
        for row in data:
            require(row["repeat"] == "0" and row["id"] in boards, "Wrong repeat/corpus ID")
            require(row["role"] in {"reference", "candidate"}, "Unexpected fingerprint role")
            require(row["role"] not in groups[row["id"]], "Duplicate role")
            validate_fingerprint(row, boards[row["id"]])
            elapsed = float(row["elapsed_ms"])
            require(math.isfinite(elapsed) and elapsed >= 0, "Invalid row time")
            groups[row["id"]][row["role"]] = row
        require(set(groups) == set(boards), "Missing corpus position")
        for group in groups.values():
            require(set(group) == {"reference", "candidate"}, "Missing role")
            require(all(group["reference"][key] == group["candidate"][key]
                        for key in ("id", "depth", "nodes", "score", "bestmove", "pv")),
                    "Archived exact fingerprints differ")
        n = len(groups)
        require((parent / "status.txt").read_text(encoding="utf-8-sig").startswith(f"PASS {n} comparisons;"),
                "Archived exact corpus did not pass")
        count += n
        folders += 1
        if parent.name.startswith("mined-"):
            mined += n
    require(count == 1072 and mined == 80 and folders == 48, "Exact corpus inventory differs")
    return {"comparisons": count, "minedComparisons": mined, "corpusFolders": folders,
            "allBestmovesPvsAndHistoriesRevalidated": True}


def exact_profiles(directory, expected_rows=20):
    results = []
    ignored = {"gen_ns", "eval_ns", "order_ns", "elapsed_ms"}
    for prefix in ("", "history-"):
        _, a = mining.read_profile(directory / f"{prefix}control-profile.tsv", expected_rows)
        fields, b = mining.read_profile(directory / f"{prefix}candidate-profile.tsv", expected_rows)
        require(set(a[0]) == set(b[0]), "Profile schema changed")
        for left, right in zip(a, b):
            require(all(left[key] == right[key] for key in fields if key not in ignored),
                    "Non-timing packed profile counter changed")
            for key in fields:
                if key not in ignored | {"id", "score", "bestmove", "pv"}:
                    integer(right[key])
            for variant, profile in ((f"{prefix}control", left), (f"{prefix}candidate", right)):
                _, plain = mining.read_profile(directory / f"{variant}-raw.tsv", expected_rows)
                selected = [row for row in plain if row["id"] == profile["id"]]
                require(len(selected) == 1 and all(selected[0][key] == profile[key]
                            for key in ("id", "depth", "nodes", "score", "bestmove", "pv")),
                        "Plain/profile fingerprint changed")
        results.append({"context": prefix or "base", "positions": len(b),
                        "referenceNodes": sum(integer(row["nodes"]) for row in a),
                        "candidateNodes": sum(integer(row["nodes"]) for row in b),
                        "allNonTimingCountersIdentical": True})
    return results


def describe(values):
    require(values and all(type(value) in {int, float} and math.isfinite(value) and value >= 0
                           for value in values), "Invalid descriptive samples")
    return {"count": len(values), "min": min(values), "p10": mining.percentile(values, 10),
            "median": statistics.median(values), "p90": mining.percentile(values, 90),
            "max": max(values)}


def depth_summary(observations):
    require(observations, "Empty depth group")
    depths = [row["depth"] for row in observations]
    return {
        "moves": len(observations), "depth": describe(depths),
        "depthHistogram": dict(sorted(Counter(depths).items())),
        "depthAtLeast": {str(n): sum(depth >= n for depth in depths) for n in (6, 7, 8, 9, 10)},
        "lastCompletedNodes": describe([row["nodes"] for row in observations]),
        "lastInfoMs": describe([row["infoMs"] for row in observations]),
        "managerElapsedMs": describe([row["managerMs"] for row in observations]),
    }


def shared_histories(observations):
    by_key = defaultdict(lambda: defaultdict(list))
    for row in observations:
        command = " ".join(row["command"].split())
        require(command.startswith("position "), "Missing full position command")
        by_key[command][row["player"]].append(row)
    pairs = []
    duplicate = unmatched = 0
    for command, roles in sorted(by_key.items()):
        if set(roles) != {mining.REFERENCE, mining.CANDIDATE}:
            unmatched += 1
            continue
        if any(len(items) != 1 for items in roles.values()):
            duplicate += 1
            continue
        reference, candidate = roles[mining.REFERENCE][0], roles[mining.CANDIDATE][0]
        require(reference["fen"] == candidate["fen"], "Shared command has different position")
        pairs.append({
            "positionCommand": command, "fen": reference["fen"],
            "referenceDepth": reference["depth"], "candidateDepth": candidate["depth"],
            "referenceNodes": reference["nodes"], "candidateNodes": candidate["nodes"],
            "candidateMinusReferenceDepth": candidate["depth"] - reference["depth"],
            "completedNodeRatio": candidate["nodes"] / reference["nodes"] if reference["nodes"] else None,
        })
    return {
        "matchedUniqueHistories": len(pairs), "unmatchedCommandKeys": unmatched,
        "duplicateSharedKeysExcluded": duplicate,
        "candidateDeeper": sum(row["candidateMinusReferenceDepth"] > 0 for row in pairs),
        "referenceDeeper": sum(row["candidateMinusReferenceDepth"] < 0 for row in pairs),
        "sameDepth": sum(row["candidateMinusReferenceDepth"] == 0 for row in pairs),
        "positions": pairs,
        "limitation": "Exact root/full history only; TT state and host scheduling are not matched. Last info excludes interrupted work; not an NPS/Elo confidence sample.",
    }


def observations(directory, validation):
    frames = mining.protocol_frames(directory / "protocol.jsonl")
    replies = validation["replyObservations"]
    require(len(frames) == len(replies), "Trace/reply count changed")
    games = []
    with (directory / "match.pgn").open(encoding="utf-8-sig") as stream:
        while (game := chess.pgn.read_game(stream)) is not None:
            games.append(game)
    joined = []
    index = 0
    for game_number, game in enumerate(games, 1):
        for ply, _ in enumerate(game.mainline_moves(), 1):
            require(index < len(frames), "Missing game observation")
            frame, reply = frames[index], replies[index]
            require((frame["player"], frame["fen"], frame["bestmove"]) ==
                    (reply["player"], reply["fen"], reply["uci"]), "Joined frame differs from validator")
            require(frame["iterations"] and frame["iterations"][-1]["depth"] == reply["info"]["depth"],
                    "Last completed root differs")
            board = validator.position_command(frame["positionCommand"])
            require(board.fen(en_passant="legal") == frame["fen"], "Joined history/FEN differs")
            joined.append({
                "player": reply["player"], "game": game_number, "gamePly": ply,
                "pieces": len(board.piece_map()), "fen": frame["fen"],
                "command": frame["positionCommand"], "depth": reply["info"]["depth"],
                "nodes": reply["info"]["nodes"], "infoMs": reply["info"]["time"],
                "playedMove": reply["uci"],
                "scoreKind": reply["info"]["score"]["kind"],
                "scoreValue": reply["info"]["score"]["value"],
                "managerMs": reply["managerElapsedMs"],
            })
            index += 1
    require(index == len(frames), "Extra/missing game observations")
    return joined, games, frames


def grouped_depths(data):
    reports = []
    for player in (mining.REFERENCE, mining.CANDIDATE):
        own = [row for row in data if row["player"] == player]
        groups = [("all", own)]
        for low, high in ((1, 8), (9, 16), (17, 24), (25, 32)):
            groups.append((f"pieces-{low}-{high}", [row for row in own if low <= row["pieces"] <= high]))
        for low, high in ((1, 16), (17, 40), (41, 80), (81, 10000)):
            groups.append((f"plies-{low}-{high}", [row for row in own if low <= row["gamePly"] <= high]))
        for name, group in groups:
            reports.append({"player": player, "scope": name,
                            "summary": depth_summary(group) if group else None})
    return reports


RULE_SOURCE = "620216d0b14b83e98c08e9fe742ebf6badc3bb13"
ORDER_VALUES = {chess.PAWN: 100, chess.KNIGHT: 320, chess.BISHOP: 330,
                chess.ROOK: 500, chess.QUEEN: 900, chess.KING: 20000}


def non_tt_order_key(board, move):
    """Frozen source rule, not a live TT or quality oracle."""
    attacker = board.piece_type_at(move.from_square)
    require(attacker in ORDER_VALUES, "Missing moving piece")
    tactical = board.is_capture(move) or move.promotion is not None
    score = 0
    if tactical:
        captured = board.piece_type_at(move.to_square)
        if captured is None or board.color_at(move.to_square) == board.turn:
            captured = chess.PAWN
        score += 10000 + ORDER_VALUES[captured] * 10 - ORDER_VALUES[attacker]
    if move.promotion is not None:
        score += 20000 + ORDER_VALUES[move.promotion]
    return (-score, move.from_square, move.to_square, move.promotion or 0)


def king_capture_audit(data, maximum=6):
    require(maximum == 6, "Fixed king audit example cap changed")
    groups = defaultdict(Counter)
    eligible = []
    root_count = 0
    for row in data:
        board = validator.position_command(row["command"])
        require(board.fen(en_passant="legal") == row["fen"], "King audit position/history mismatch")
        legal = list(board.legal_moves)
        require(legal, "Archived live root has no legal moves")
        king_captures = [move for move in legal
                         if board.piece_type_at(move.from_square) == chess.KING
                         and board.is_capture(move)]
        quiets = [move for move in legal if not board.is_capture(move) and move.promotion is None]
        ordered = sorted(legal, key=lambda move: non_tt_order_key(board, move))
        cap_rows = []
        for move in sorted(king_captures, key=lambda move: non_tt_order_key(board, move)):
            key = non_tt_order_key(board, move)
            quiets_before = sum(non_tt_order_key(board, quiet)[0] < key[0] for quiet in quiets)
            cap_rows.append({
                "uci": board.uci(move), "victim": chess.piece_name(board.piece_type_at(move.to_square)),
                "staticPriorityScore": -key[0], "quietsBefore": quiets_before,
                "nonTtModelRankOneBased": ordered.index(move) + 1,
            })
        played = board.parse_uci(row["playedMove"])
        require(played in legal, "King audit played move illegal")
        behind = bool(cap_rows) and any(item["quietsBefore"] > 0 for item in cap_rows)
        pieces = len(board.piece_map())
        material = "pieces-1-8" if pieces <= 8 else "pieces-9-16" if pieces <= 16 else "pieces-17-24" if pieces <= 24 else "pieces-25-32"
        color = "white" if board.turn else "black"
        labels = [("both", "all"), (row["player"], "all"), (row["player"], color),
                  (row["player"], material)]
        for label in labels:
            stats = groups[label]
            stats["roots"] += 1
            stats["legalMoves"] += len(legal)
            stats["rootsWithLegalKingCapture"] += bool(king_captures)
            stats["legalKingCaptureMoves"] += len(king_captures)
            stats["rootsWithKingCaptureBehindQuiet"] += behind
            stats["playedKingCaptures"] += played in king_captures
        root_count += 1
        if (behind and row["scoreKind"] == "cp" and abs(row["scoreValue"]) <= 1000
                and row["depth"] >= 5 and row["gamePly"] >= 16):
            eligible.append({
                "game": row["game"], "gamePly": row["gamePly"],
                "openingPair": (row["game"] - 1) // 2 + 1,
                "player": row["player"], "color": color, "pieces": pieces,
                "depth": row["depth"], "ownCp": row["scoreValue"],
                "fen": row["fen"], "canonical": validator.fen_key(board),
                "positionCommand": row["command"], "playedMove": row["playedMove"],
                "quietMoves": len(quiets), "legalKingCaptures": cap_rows,
            })
    selected, pairs, positions = [], set(), set()
    for row in sorted(eligible, key=lambda item: (item["gamePly"], item["game"])):
        if row["openingPair"] in pairs or row["canonical"] in positions:
            continue
        selected.append(row)
        pairs.add(row["openingPair"])
        positions.add(row["canonical"])
        if len(selected) == maximum:
            break
    return {
        "ruleSource": RULE_SOURCE,
        "model": "Frozen nonTT MVV-LVA only. Actual TT priority/history state and node ordering are not reconstructed; quiet/capture priority separation is modeled, not move quality.",
        "roots": root_count,
        "groups": [{"player": player, "scope": scope, "counts": dict(stats)}
                   for (player, scope), stats in sorted(groups.items())],
        "eligibleRoots": len(eligible),
        "eligibleOpeningPairs": len({row["openingPair"] for row in eligible}),
        "selected": selected, "selectedOpeningPairs": len(pairs),
        "shouldConsiderOrderingOnlyTrial": len(pairs) >= 2,
        "selection": "CP abs<=1000,depth>=5,gameply>=16,king capture behind quiet; first by ply/game,one per color pair,canonical dedup,cap6,regardless of outcome.",
        "interpretation": "Priority opportunity, not a proven engine error, oracle preference or strength gain. No source change is justified before independent score/root gates.",
    }


def analyze(root):
    manifest_path = mining.unique_file(root, "**/throughput-cloud/manifest.json")
    directory = mining.unique_file(root, "**/cloud-smoke/config.json").parent
    manifest = mining.verify_manifest(manifest_path, SOURCE, "packed-ordering")
    require(manifest["historyControlFeatures"] == FEATURES and
            manifest["historyCandidateFeatures"] == FEATURES + ["packed-ordering"],
            "Packed role lineage differs")
    provenance = read_json(directory / "provenance.json")
    require(provenance["sourceCommit"] == SOURCE and provenance["experiment"] == "packed-ordering",
            "Packed provenance differs")
    require(provenance["additionalMinedExactComparisons"] == 80, "Mined provenance missing")
    require(read_json(manifest_path.parent / "mined-verification.json") ==
            {"status": "PASS", "additionalMinedExactChecks": 80, "seed": 20261215},
            "Mined gate differs")
    inputs = [path for path in root.rglob("*") if path.is_file()]
    hashes = {str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in inputs}
    validation = validator.validate_run(directory)
    joined, games, frames = observations(directory, validation)
    losses = mining.clean_loss_positions(games, frames)
    for position in losses["selected"]:
        key = " ".join(position["fen"].split()[:4])
        position["overlapsPriorMinedGate"] = key in PRIOR_MINED
    report = {
        "status": "PASS",
        "lineage": {"source": SOURCE, "run": RUN, "artifact": ARTIFACT,
                    "referenceFeatures": FEATURES, "candidateFeatures": FEATURES + ["packed-ordering"]},
        "validation": {key: value for key, value in validation.items() if key != "replyObservations"},
        "exactGateRecovery": gate_exact_corpora(manifest_path.parent),
        "profileRecovery": exact_profiles(manifest_path.parent),
        "depthGroups": grouped_depths(joined),
        "kingCaptureAudit": king_capture_audit(joined),
        "sharedFullHistories": shared_histories(joined),
        "cleanLosses": losses, "rootStability": mining.root_stability(frames),
        "inputSha256": hashes, "engineBuildsSearchesGames": 0,
        "interpretation": "Descriptive report-only evidence from reused openings. Neutral smoke score retained; no optimality, error, near-tie, NPS/Elo or default-promotion claim.",
    }
    require(all(hashlib.sha256(path.read_bytes()).hexdigest() == hashes[str(path)] for path in inputs),
            "Analysis modified input reports")
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    guard = mining.guard_analysis_commit()
    require(not args.output.exists(), "Fresh output directory required")
    result = analyze(args.input)
    result["guard"] = guard
    args.output.mkdir(parents=True)
    text = json.dumps(result, indent=2, allow_nan=False)
    (args.output / "report.json").write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
