"""Run isolated Ctrl+C/Break smoke without signalling the Actions parent."""
import json,os,queue,signal,subprocess,sys,threading,time
from pathlib import Path
def main():
    argv=json.loads(Path(sys.argv[1]).read_text());out=Path(sys.argv[2])
    flags=subprocess.CREATE_NEW_PROCESS_GROUP if sys.platform=="win32" else 0
    process=subprocess.Popen(argv,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,
                             creationflags=flags,start_new_session=(sys.platform!="win32"))
    lines=[];events=queue.Queue()
    def reader():
        for line in process.stdout:
            lines.append(line);events.put(line)
        events.put(None)
    thread=threading.Thread(target=reader,daemon=True);thread.start()
    deadline=time.monotonic()+180
    while True:
        line=events.get(timeout=max(0.1,deadline-time.monotonic()))
        if line is None:raise RuntimeError("Datagen exited before READY: "+"".join(lines))
        if "DATAGEN_READY:" in line:break
        if time.monotonic()>deadline:raise TimeoutError("No READY")
    time.sleep(.1)
    if sys.platform=="win32":os.kill(process.pid,signal.CTRL_BREAK_EVENT)
    else:os.kill(process.pid,getattr(signal,sys.argv[3] if len(sys.argv)>3 else "SIGINT"))
    process.wait(timeout=180);thread.join(timeout=5)
    out.write_text("".join(lines),encoding="utf-8")
    assert process.returncode==0,(process.returncode,"".join(lines))
if __name__=="__main__":main()
