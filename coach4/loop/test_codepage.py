"""Hosted Windows only: a fresh shared console for each input/output pair."""
import ctypes
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent

if sys.argv[1] == "bytes":
    print(sys.stdin.buffer.read().hex())
elif sys.argv[1] == "console":
    _, _, input_cp, output_cp, stockfish, result = sys.argv
    kernel = ctypes.windll.kernel32
    assert kernel.SetConsoleCP(int(input_cp)) and kernel.SetConsoleOutputCP(int(output_cp))
    subprocess.run(["powershell.exe","-NoProfile","-ExecutionPolicy","Bypass","-File",
                    str(HERE/"test_codepage.ps1"),stockfish,result], check=True,timeout=100)
else:
    stockfish = str(Path(sys.argv[1]).resolve(strict=True))
    with tempfile.TemporaryDirectory() as tmp:
        all_rows = []
        for cp_in, cp_out in [(437,437),(437,65001),(65001,437),(65001,65001)]:
            result = Path(tmp)/f"{cp_in}-{cp_out}.json"
            subprocess.run([sys.executable,"-B",__file__,"console",str(cp_in),str(cp_out),stockfish,str(result)],
                           creationflags=subprocess.CREATE_NEW_CONSOLE,timeout=120,check=True)
            rows = json.loads(result.read_text(encoding="utf-8-sig"))
            for row in rows:
                print("PROBE",json.dumps(row),flush=True)
                assert row["input"]==cp_in and row["output"]==(65001 if row["case"]=="old-pools-output-only" else cp_out)
                assert row["new"].startswith("id name Stockfish 19")
                expected_failure = cp_in == 65001 or row["case"] == "forced-preamble"
                assert row["exit"] == 0 and row["old"] != expected_failure
                assert row["bytes"].startswith("efbbbf") == expected_failure
                if expected_failure:
                    assert "Unknown command" in row["first"]
            all_rows.extend(rows)
        assert any(not r["old"] and r["bytes"].startswith("efbbbf") for r in all_rows)
