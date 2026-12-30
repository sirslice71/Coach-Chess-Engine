"""Compare the opt-in Rust coach2-uci front end with the released Coach2 UciSession.

Reference rows come from scripts/coach2_uci_reference.mjs, which sends each
script command to the frozen Coach2 v2.0.0 UciSession (OpeningVariety off).
The verifier waits for bestmove after go. Other commands use isready
as a delimiter, since readyok may arrive during an asynchronous search.

Modes:
- exact: every response line must be identical (go depth, depth-1 clock
  shortcuts, terminal positions, errors, option rejections).
- shape: timed searches. Both sides answer one info line and one bestmove;
  the Rust move must be a reference root legal move, and "0000" only where
  the reference also has no move.
- options: all released option lines and their order must match exactly.
Both sessions explicitly disable OpeningVariety for these search-only gates.

One deliberate Coach3 policy difference (user decision, 2026-12-17) is
applied to the reference, never waived: a refused `position` command, which
released 2.0.0 answers with an info string and an unprompted `bestmove 0000`,
prints nothing in Coach3; every `go` after it, until an accepted `position`
or `ucinewgame`, answers NO_POSITION exactly. The report lists every row the
policy touched under "policyRows".

The draw-policy rows pinned in reference-inputs/coach2-draw-policy-changes.jsonl
(user decision, 2026-12-17; see coach2_policy_changes.py) must match their
pinned Coach3 lines exactly; the report lists them under "drawPolicyRows".
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
import threading
from pathlib import Path

from coach2_policy_changes import DEFAULT_PATH as DEFAULT_POLICY_PATH, PolicyChanges

ID = re.compile(r"^[A-Za-z0-9_.-]{1,64}$")
COMMAND = re.compile(r"^[A-Za-z0-9 /+.-]{1,4000}$")
MOVE = re.compile(r"^[a-h][1-8][a-h][1-8][nbrq]?$")
MODES = ("exact", "shape", "options")
NOT_PORTED = ()
INFO = re.compile(r"^info depth \d+ score (cp|mate) -?\d+( lowerbound| upperbound)? nodes \d+( pv( [a-h][1-8][a-h][1-8][nbrq]?)+)?$")
TIMEOUT_S = 120
NO_POSITION = ["info string No valid position: the last position command was refused", "bestmove 0000"]


class RefusedPositionPolicy:
    """Coach3's expected answer where it deliberately differs from 2.0.0."""

    def __init__(self) -> None:
        self.refused = False

    def expect(self, command: str, ref_lines: list[str]) -> tuple[list[str], str] | None:
        """Return (expected lines, reason) for a policy row, else None."""
        word = command.split()[0] if command.split() else ""
        if word == "position":
            if (len(ref_lines) == 2 and ref_lines[0].startswith("info string ")
                    and ref_lines[1] == "bestmove 0000"):
                self.refused = True
                return [], "refused position is silent"
            self.refused = False
            return None
        if word == "ucinewgame":
            self.refused = False
            return None
        if word == "go" and self.refused:
            return list(NO_POSITION), "go after a refused position"
        return None


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def parse_script(text: str) -> list[dict]:
    rows = []
    seen = set()
    for number, raw in enumerate(text.split("\n"), 1):
        line = raw.rstrip("\r")
        if not line.strip():
            continue
        parts = line.split("\t")
        require(len(parts) == 4, f"uci script line {number} needs 4 tab-separated fields")
        session, row_id, mode, command = parts
        require(bool(ID.match(session)) and bool(ID.match(row_id)), f"bad session or id on line {number}")
        require(row_id not in seen, f"duplicate id {row_id}")
        seen.add(row_id)
        require(mode in MODES, f"bad mode for {row_id}")
        require(bool(COMMAND.match(command)), f"bad command for {row_id}")
        require(command.split()[0] not in ("quit", "isready"), f"{row_id}: reserved command")
        rows.append({"session": session, "id": row_id, "mode": mode, "command": command})
    require(bool(rows), "no uci commands")
    return rows


def read_reference(text: str, rows: list[dict]) -> list[dict]:
    refs = [json.loads(line) for line in text.split("\n") if line.strip()]
    require(len(refs) == len(rows), f"reference has {len(refs)} rows, script has {len(rows)}")
    for ref, row in zip(refs, rows):
        for key in ("id", "session", "mode", "command"):
            require(ref.get(key) == row[key], f"{row['id']}: reference {key} differs from script")
        require(isinstance(ref.get("lines"), list) and all(isinstance(x, str) for x in ref["lines"]),
                f"{row['id']}: reference lines missing")
        if row["mode"] == "shape":
            require(isinstance(ref.get("legal"), list) and all(MOVE.match(m) for m in ref["legal"]),
                    f"{row['id']}: reference legal moves missing")
    return refs


class Engine:
    def __init__(self, executable: str) -> None:
        self.proc = subprocess.Popen([executable], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE)
        self.stderr: list[bytes] = []
        threading.Thread(target=lambda: self.stderr.extend(self.proc.stderr), daemon=True).start()

    def ask(self, command: str) -> list[str]:
        assert self.proc.stdin and self.proc.stdout
        words = command.split()
        search = words[:1] == ["go"]
        if search and ("infinite" in words or "ponder" in words):
            suffix = "\nstop\n"
        else:
            suffix = "\n" if search else "\nisready\n"
        self.proc.stdin.write((command + suffix).encode("utf-8"))
        self.proc.stdin.flush()
        lines: list[str] = []
        box: dict = {}

        def read() -> None:
            while True:
                raw = self.proc.stdout.readline()
                if not raw:
                    box["eof"] = True
                    return
                text = raw.decode("utf-8").rstrip("\r\n")
                if not search and text == "readyok":
                    return
                lines.append(text)
                if search and text.startswith("bestmove "):
                    return

        reader = threading.Thread(target=read, daemon=True)
        reader.start()
        reader.join(TIMEOUT_S)
        require(not reader.is_alive(), f"engine did not answer {command!r} within {TIMEOUT_S}s")
        require("eof" not in box, f"engine exited after {command!r}")
        return lines

    def close(self) -> None:
        try:
            assert self.proc.stdin
            self.proc.stdin.write(b"quit\n")
            self.proc.stdin.flush()
            self.proc.stdin.close()
        except OSError:
            pass
        code = self.proc.wait(TIMEOUT_S)
        require(code == 0, f"engine exit code {code}")
        require(not b"".join(self.stderr).strip(), "engine wrote to stderr")


def compare(row: dict, ref: dict, got: list[str]) -> str | None:
    want = ref["lines"]
    if row["mode"] == "exact":
        return None if got == want else f"expected {want!r}, got {got!r}"
    if row["mode"] == "options":
        if not got or got[-1] != "uciok":
            return "uci answer must end with uciok"
        expected_options = [line for line in want if line.startswith("option name ")]
        actual_options = [line for line in got if line.startswith("option name ")]
        return None if actual_options == expected_options else f"option order/value mismatch: {actual_options!r} versus {expected_options!r}"
    if len(got) != 2 or not INFO.match(got[0]) or not got[1].startswith("bestmove "):
        return f"bad timed answer {got!r}"
    require(len(want) == 2 and want[1].startswith("bestmove "), f"{row['id']}: bad reference timed answer")
    best, ref_best = got[1].split()[1], want[1].split()[1]
    if (best == "0000") != (ref_best == "0000"):
        return f"bestmove {best} versus reference {ref_best}"
    if best != "0000" and best not in ref["legal"]:
        return f"bestmove {best} is not a root legal move"
    return None


def verify(executable: str, rows: list[dict], refs: list[dict],
           policy_path: str | Path | None = DEFAULT_POLICY_PATH) -> dict:
    mismatches = []
    policy_rows = []
    draw = PolicyChanges("uci", policy_path)
    policy = RefusedPositionPolicy()
    counts = {mode: 0 for mode in MODES}
    nonempty = 0
    engine = None
    current = None
    try:
        for row, ref in zip(rows, refs):
            if row["session"] != current:
                if engine:
                    engine.close()
                engine = Engine(executable)
                require(engine.ask("setoption name OpeningVariety value false") == [], "Disable opening variety for deterministic search gate")
                current = row["session"]
                policy = RefusedPositionPolicy()
            got = engine.ask(row["command"])
            counts[row["mode"]] += 1
            nonempty += bool(ref["lines"])
            expected = policy.expect(row["command"], ref["lines"])
            pinned = None if expected is not None else draw.expected(row["id"], ref["lines"])
            if pinned is not None:
                problem = compare({**row, "mode": "exact"}, {**ref, "lines": pinned}, got)
            elif expected is None:
                problem = compare(row, ref, got)
            else:
                lines, reason = expected
                policy_rows.append({"id": row["id"], "command": row["command"], "reason": reason,
                                    "released": ref["lines"], "coach3": lines})
                problem = compare({**row, "mode": "exact"}, {**ref, "lines": lines}, got)
            if problem:
                mismatches.append({"id": row["id"], "command": row["command"], "problem": problem})
    finally:
        if engine:
            engine.close()
    for problem in draw.finish():
        mismatches.append({"id": "-", "command": "-", "problem": problem})
    return {"rows": len(rows), "modes": counts, "answeredCommands": nonempty, "mismatches": mismatches,
            "policyRows": policy_rows, "drawPolicyRows": [item["id"] for item in draw.rows]}


def coverage(refs: list[dict]) -> None:
    lines = [line for ref in refs for line in ref["lines"]]
    cases = {
        "mate score": re.compile(r"score mate -?[1-9]"),
        "no legal moves": re.compile(r"^info depth 0 score (mate 0|cp 0) nodes 0$"),
        "null bestmove": re.compile(r"^bestmove 0000$"),
        "option rejection": re.compile(r"^info string \S.* rejected: "),
        "illegal move": re.compile(r"^info string Illegal UCI move: "),
        "unsupported go": re.compile(r"^info string .*not supported"),
    }
    for name, pattern in cases.items():
        require(any(pattern.search(line) for line in lines), f"script no longer covers {name}")
    require(sum(ref["mode"] == "exact" and any(l.startswith("bestmove ") and l != "bestmove 0000"
                                                 for l in ref["lines"]) for ref in refs) >= 100,
            "script needs at least 100 exact searched answers")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--executable", required=True)
    parser.add_argument("--script", required=True)
    parser.add_argument("--reference", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--policy-changes", default=str(DEFAULT_POLICY_PATH),
                        help="pinned Coach3 policy rows (JSONL), or 'none' for released-only parity")
    args = parser.parse_args()
    script_bytes = Path(args.script).read_bytes()
    rows = parse_script(script_bytes.decode("utf-8"))
    refs = read_reference(Path(args.reference).read_bytes().decode("utf-8"), rows)
    coverage(refs)
    result = verify(args.executable, rows, refs, args.policy_changes)
    result["status"] = "PASS" if not result["mismatches"] else "FAIL"
    result["executableSha256"] = hashlib.sha256(Path(args.executable).read_bytes()).hexdigest()
    result["scriptSha256"] = hashlib.sha256(script_bytes).hexdigest()
    Path(args.report).parent.mkdir(parents=True, exist_ok=True)
    Path(args.report).write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    summary = {k: result[k] for k in ("status", "rows", "modes", "answeredCommands")}
    summary["mismatches"] = len(result["mismatches"])
    summary["policyRows"] = len(result["policyRows"])
    summary["drawPolicyRows"] = len(result["drawPolicyRows"])
    print(json.dumps(summary, indent=2))
    for item in result["mismatches"][:10]:
        print(json.dumps(item), file=sys.stderr)
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
