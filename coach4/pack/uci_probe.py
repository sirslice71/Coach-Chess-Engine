"""One short UCI handshake, no native shell pipeline or console text writer."""
import argparse
from pathlib import Path
import subprocess
import sys
import threading


HANDSHAKE = b"uci\n"


def probe(engine, mode, net=None, timeout=15):
    engine = Path(engine).resolve(strict=True)
    # Coach accepts UTF-8 EvalFile paths. Teacher input is strictly ASCII.
    payload = HANDSHAKE
    if mode == "coach":
        if not net or "\n" in net or "\r" in net:
            raise ValueError("Invalid EvalFile path")
        payload += b"setoption name EvalFile value " + net.encode("utf-8") + b"\nisready\n"
    if mode != "opponent":
        payload += b"quit\n"
    lines = []
    timed_out = threading.Event()
    with subprocess.Popen([str(engine)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, cwd=engine.parent if mode == "opponent" else None) as child:
        def expire():
            timed_out.set()
            child.kill()

        timer = threading.Timer(timeout, expire)
        timer.start()
        try:
            try:
                child.stdin.write(payload)
                child.stdin.flush()
                if mode != "opponent":
                    child.stdin.close()
                for raw in child.stdout:
                    line = raw.decode("utf-8", "replace").rstrip()
                    lines.append(line)
                    if mode == "opponent" and line.strip() == "uciok" and not child.stdin.closed:
                        # Some engines change readers after uciok.
                        child.stdin.write(b"isready\nquit\n")
                        child.stdin.close()
            except BrokenPipeError:
                lines.extend(raw.decode("utf-8", "replace").rstrip() for raw in child.stdout)
            code = child.wait()
        finally:
            timer.cancel()
            timer.join()
            if child.poll() is None:
                child.kill()
    preview = " | ".join(line[:240] for line in lines[:8]) or "<no output>"
    if timed_out.is_set():
        raise RuntimeError(f"{engine} timed out after {timeout}s. First lines: {preview}")
    if code:
        raise RuntimeError(f"{engine} exited {code}. First lines: {preview}")
    if mode == "teacher":
        for line in lines:
            if line == "id name Stockfish 19" or line.startswith("id name Stockfish 19 "):
                return line
        raise RuntimeError(f"Teacher must report id name Stockfish 19. First lines: {preview}")
    if mode == "opponent" and not any(line.strip() == "uciok" for line in lines):
        raise RuntimeError(f"{engine} did not answer uci. First lines: {preview}")
    return "\n".join(lines)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("engine")
    parser.add_argument("mode", choices=["teacher","coach","opponent"])
    parser.add_argument("net", nargs="?")
    args = parser.parse_args()
    # Keep diagnostic transport back to Windows PowerShell independent of its code page.
    sys.stdout.reconfigure(encoding="ascii", errors="backslashreplace")
    try:
        print(probe(args.engine, args.mode, args.net))
    except (OSError, RuntimeError, ValueError) as exc:
        print(exc)
        sys.exit(1)
