"""Send finite searches one at a time, retaining the full engine transcript."""
import subprocess
import threading


def uci_batch(exe, commands, timeout=3600):
    output = []
    with subprocess.Popen([str(exe)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as child:
        expired = threading.Event()

        def kill():
            expired.set()
            child.kill()

        timer = threading.Timer(timeout, kill)
        timer.start()
        try:
            for command in commands:
                print(command, file=child.stdin, flush=True)
                word = command.strip().partition(" ")[0]
                end = {"go": "bestmove ", "uci": "uciok", "isready": "readyok"}.get(word)
                if end:
                    for line in child.stdout:
                        output.append(line)
                        if line.startswith(end):
                            break
                    else:
                        raise RuntimeError(f"{exe} exited waiting for {end} after {command}")
            print("quit", file=child.stdin, flush=True)
            child.stdin.close()
            output.extend(child.stdout)
            if child.wait():
                raise subprocess.CalledProcessError(child.returncode, [str(exe)])
        finally:
            timer.cancel()
            timer.join()
            if child.poll() is None:
                child.kill()
            if expired.is_set():
                raise subprocess.TimeoutExpired(str(exe), timeout)
    return "".join(output)
