"""Validate the held-out Coach2-versus-Coach3 openings and write the match EPD.

Uses the external chess 1.11.2 rules library. Every start must be legal, 12
plies long, distinct from the others, and different from the 16 smoke starts in
src/fixtures.rs, so this comparison does not reuse earlier smoke positions.
"""
from __future__ import annotations

import argparse
import re
from pathlib import Path

import chess

ID = re.compile(r"^[a-z0-9-]{1,48}$")
UCI = re.compile(r"^[a-h][1-8][a-h][1-8][nbrq]?$")
SMOKE_MOVES = re.compile(r'moves:\s*"([a-h1-8nbrq ]+)"')
PLIES = 12
PAIRS = 24


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def key(board: chess.Board) -> str:
    return " ".join(board.fen(en_passant="legal").split()[:4])


def play(moves: str) -> chess.Board:
    board = chess.Board()
    for text in moves.split():
        require(bool(UCI.match(text)), f"Malformed move {text}")
        move = chess.Move.from_uci(text)
        require(move in board.legal_moves, f"Illegal opening move {text}")
        board.push(move)
    return board


def smoke_keys(fixtures_source: str) -> set[str]:
    start = fixtures_source.index("SMOKE_OPENINGS")
    end = fixtures_source.index("];", start)
    lines = SMOKE_MOVES.findall(fixtures_source[start:end])
    require(len(lines) == 16, "Expected the 16 smoke starts in src/fixtures.rs")
    return {key(play(line)) for line in lines}


def parse_openings(text: str, smoke: set[str], pairs: int = PAIRS, offset: int = 0) -> list[dict]:
    require(pairs > 0 and offset >= 0, "Invalid pair count or offset")
    rows, ids, positions = [], set(), set()
    for number, raw in enumerate(text.split("\n"), 1):
        line = raw.rstrip("\r")
        if not line:
            continue
        parts = line.split("\t")
        require(len(parts) == 2, f"Opening line {number} needs id and moves")
        opening_id, moves = parts
        require(bool(ID.match(opening_id)) and opening_id not in ids, f"Bad or duplicate id on line {number}")
        require(len(moves.split()) == PLIES, f"{opening_id}: expected {PLIES} plies")
        board = play(moves)
        require(not board.is_game_over(claim_draw=True), f"{opening_id}: start is already over")
        position = key(board)
        require(position not in positions, f"{opening_id}: duplicate start position")
        require(position not in smoke, f"{opening_id}: reuses a smoke start")
        ids.add(opening_id)
        positions.add(position)
        rows.append({"id": opening_id, "moves": moves, "epd": position})
    require(len(rows) >= offset + pairs, f"Need {offset + pairs} openings, found {len(rows)}")
    return rows[offset:offset + pairs]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--openings", required=True)
    parser.add_argument("--fixtures", required=True)
    parser.add_argument("--epd", required=True)
    parser.add_argument("--pairs", type=int, default=PAIRS)
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--additional-openings")
    args = parser.parse_args()
    smoke = smoke_keys(Path(args.fixtures).read_text(encoding="utf-8"))
    text = Path(args.openings).read_text(encoding="utf-8")
    if args.offset + args.pairs > PAIRS and args.additional_openings:
        text = text.rstrip("\n") + "\n" + Path(args.additional_openings).read_text(encoding="utf-8")
    rows = parse_openings(text, smoke, args.pairs, args.offset)
    out = Path(args.epd)
    require(not out.exists(), "Refusing to overwrite an opening file")
    out.write_text("".join(f"{row['epd']} id \"{row['id']}\";\n" for row in rows), encoding="ascii", newline="\n")
    print(f"Prepared {len(rows)} held-out paired starts")


if __name__ == "__main__":
    main()
