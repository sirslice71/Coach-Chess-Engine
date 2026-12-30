"""Only fixed searches, no games. Run in hosted CI with the speed401 fixtures."""
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
import time
import chess

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "speed401"))
from parity import cases, extract, search


def extra():
    rng = random.Random(410)
    jobs = []
    for i in range(48):
        # Independent legal positions, no evaluation or engine move selection.
        board = chess.Board()
        for _ in range(10 + i):
            choices = list(board.legal_moves)
            if not choices:
                break
            board.push(rng.choice(choices))
        jobs.append((f"extra{i}", "fen " + board.fen(), "6"))
    assert len(set(j[1] for j in jobs)) == 48
    return jobs


def bench(binary):
    lines = subprocess.check_output([binary, "bench", "5"], text=True).splitlines()
    return [row.split("\t")[:4] + row.split("\t")[6:] for row in lines]


def compare(net):
    jobs = cases() + extra()
    old = search("./base-uci", net, None, jobs)
    new = search("./speed-uci", net, None, jobs)
    for a,b in zip(old,new,strict=True):
        assert a == b,(a,b)
    print("PARITY",net,len(new),"positions matched including scores, depths, PV, nodes and bestmove",flush=True)
    assert bench("./base-coach") == bench("./speed-coach")
    print("BENCH matched",flush=True)


class Engine:
    def __init__(self,binary,net):
        self.p = subprocess.Popen([binary],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
        self.send("uci")
        header = self.until("uciok")
        if binary=="./speed-uci":
            assert "option name Threads type spin default 1 min 1 max 64" in header
        self.send(f"setoption name Hash value 8\nsetoption name OpeningVariety value false\nsetoption name EvalFile value {net}\nisready")
        response = self.until("readyok")
        assert any(("EvalFile off:" if net=="none" else "loaded: (768 -> 2048)") in line for line in response),response

    def send(self,text):
        print(text,file=self.p.stdin,flush=True)

    def until(self,end):
        lines=[]
        for line in self.p.stdout:
            lines.append(line.strip())
            if line.startswith(end):
                return lines
        raise AssertionError((self.p.poll(),lines))

    def check(self,board):
        lines = self.until("bestmove ")
        info, best = lines
        assert info.startswith("info depth "),lines
        mv = best.split()[1]
        if board.legal_moves.count():
            assert chess.Move.from_uci(mv) in board.legal_moves,(board.fen(),lines)
        else:
            assert mv=="0000"
        pv = info.partition(" pv ")[2].split()
        if pv:
            assert pv[0]==mv,lines
            child = board.copy()
            for move in pv:
                assert chess.Move.from_uci(move) in child.legal_moves,(child.fen(),lines)
                child.push_uci(move)
        return info

    def quit(self):
        self.send("quit")
        assert self.p.wait(timeout=8)==0


def stress(net):
    e = Engine("./speed-uci",net)
    for n in (1,2,4):
        e.send(f"setoption name Threads value {n}")
        for fen,score in [("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1","mate 1"),
                          ("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1","cp 0"),
                          ("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1","mate 0"),
                          ("7k/8/6K1/8/8/8/8/8 w - - 0 1","cp 0")]:
            e.send("position fen "+fen+"\ngo depth 4")
            info = e.check(chess.Board(fen))
            assert "score "+score+" " in info,info
    e.send("setoption name Threads value 1\nposition startpos\ngo nodes 1234")
    assert " nodes 1234 " in e.check(chess.Board())
    jobs = extra()
    for n in (2,4,8):
        for i,(_,pos,_) in enumerate(jobs):
            board = chess.Board(pos[4:])
            e.send(f"setoption name Threads value {n}\nposition {pos}")
            kind = i%8
            if kind==0:
                e.send("go depth 4")
            elif kind==1:
                e.send("go movetime 15")
            else:
                e.send("go ponder movetime 20" if kind>=6 else "go infinite")
                time.sleep(.005*(i%5))
                e.send(["","","stop","ucinewgame","setoption name Hash value "+str(i%5+1),
                        "setoption name Threads value 2","ponderhit","stop"][kind])
            info = e.check(board)
            assert " nps " in info,info
            e.send("isready")
            assert e.until("readyok")==["readyok"]
        print("STRESS",net,n,"threads",len(jobs),"legal",flush=True)
    e.send("setoption name Threads value 64\nposition startpos\ngo depth 2")
    e.check(chess.Board())
    e.send("go infinite")
    e.quit()
    # A ponder result must stay private until the GUI hits or stops.
    e = Engine("./speed-uci",net)
    e.send("setoption name Threads value 4\nposition startpos\ngo ponder movetime 25")
    time.sleep(.08)
    e.send("isready")
    assert e.until("readyok")==["readyok"]
    e.send("ponderhit")
    e.check(chess.Board())
    e.send("go ponder wtime 30000 btime 30000")
    e.quit()


def timing(net):
    engines=[Engine(path,net) for path in ("./base-uci","./speed-uci")]
    samples=[[],[]]
    jobs=extra()[1:6]
    for i in range(12):
        for j in (i%2,1-i%2):
            e=engines[j]
            total=elapsed=0
            for _,pos,_ in jobs:
                e.send("position "+pos+"\nisready")
                e.until("readyok")
                start=time.perf_counter()
                e.send("go depth 9")
                lines=e.until("bestmove ")
                elapsed+=time.perf_counter()-start
                total+=int(re.search(r" nodes (\d+)",lines[0])[1])
            if i:
                samples[j].append(round(total/elapsed))
    for e in engines:
        e.quit()
    for name,values in zip(("base","smp1"),samples):
        print("TIMING",net,name,statistics.median(values),min(values),max(values),values,flush=True)


def scaling(net):
    # Twelve opening/middlegame positions and the twenty STS jobs from RC57.
    rc = cases()[37:]
    jobs = rc[:12] + rc[-20:]
    assert len(set(pos for _,pos,_ in jobs)) == 32
    e = Engine("./speed-uci", net)
    samples = {n: [] for n in (1,2,4)}
    for n in samples:
        e.send(f"setoption name Threads value {n}\nposition startpos\ngo depth 6")
        e.until("bestmove ")
    for repeat in range(3):
        for i,(name,pos,depth) in enumerate(jobs):
            order = [1,2,4]
            k = (i+repeat)%3
            for n in order[k:]+order[:k]:
                e.send(f"setoption name Threads value {n}\nucinewgame\nposition {pos}\nisready")
                assert e.until("readyok") == ["readyok"]
                start = time.perf_counter()
                e.send(f"go depth {depth}")
                info,best = e.until("bestmove ")
                elapsed = time.perf_counter()-start
                assert info.startswith(f"info depth {depth} "), (name,info,best)
                nodes = int(re.search(r" nodes (\d+)",info)[1])
                samples[n].append((elapsed,nodes))
                print("SAMPLE", repeat+1,name,n,elapsed,nodes)
    e.quit()
    base = sum(t for t,_ in samples[1])
    for n,rows in samples.items():
        times = [sum(t for t,_ in rows[i:i+32]) for i in (0,32,64)]
        nodes = sum(x for _,x in rows)
        wins = sum(sum(rows[i][0] for i in indices)<sum(samples[1][i][0] for i in indices)
                   for indices in (range(k,96,32) for k in range(32)))
        print("SCALING",n,times,"seconds",sum(times),"speedup",base/sum(times),
              "nodes",nodes,"nps",round(nodes/sum(times)),"faster positions",wins)


if __name__=="__main__":
    mode=sys.argv[1]
    net=extract()
    if mode=="scaling":
        scaling(net)
    elif mode=="stress":
        for target in ("none",net):
            stress(target)
    elif mode=="timing":
        for target in ("none",net):
            timing(target)
    else:
        compare(net if mode=="net" else "none")
