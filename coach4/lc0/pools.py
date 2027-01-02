"""Only frozen V2 raw400 self-play text. No binpack reader or in-place edits."""
import hashlib
import itertools
import json
import os
from pathlib import Path
import shutil
import tempfile

from teacher import ROOT, OPTIONS, label
from label_transforms import raw_spec, mate_sign

TEXT = "positions-00.txt"
SCORES = "scores-00.tsv"
FILES = (TEXT, SCORES, "games-00.tsv", "zobrist.bin")
OUTPUTS = (*FILES,"q-white.txt")
UNITS = "lc0-q-leela-cap-v1"
BLOCK = 512


def sha(file):
    h = hashlib.sha256()
    with file.open("rb") as f:
        for block in iter(lambda: f.read(1024*1024), b""):
            h.update(block)
    return h.hexdigest()


def read(file):
    return json.loads(file.read_text(encoding="utf-8-sig"))


def checksum(obj):
    return hashlib.sha256(json.dumps(obj,sort_keys=True,allow_nan=False).encode()).hexdigest()


def save(path, obj):
    tmp = path.with_suffix(".tmp")
    with tmp.open("w",encoding="utf-8") as f:
        json.dump(obj,f,allow_nan=False)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp,path)


def sources(data):
    expected = raw_spec(map_file=ROOT/"datagen/maps/leela-raw-cp-v2.tsv")["knots"]
    result, seen = [], set()
    root = data/"selfplay-relabel"
    for folder in sorted(root.iterdir()):
        if not (folder/"COMPLETE").is_file() or (folder/"INCOMPLETE").exists():
            continue
        meta = read(folder/"metadata.json")
        spec = meta.get("label_transform",{})
        filt = meta.get("row_filter",{})
        if not (meta.get("schema")==3 and meta.get("uniform_weight") is True
                and meta.get("relabelled_training_only") is True
                and meta.get("score_units")=="raw-sf-calibrated-to-leela-cap-v1"
                and spec.get("mode")=="monotone" and spec.get("cap")==2500
                and spec.get("knots")==expected and filt.get("max_abs_raw")==400
                and filt.get("mates_excluded") is True):
            if folder.name.endswith("-leela-v2-raw400"):
                raise ValueError(f"Invalid or V1 pool under V2 name: {folder}")
            continue
        counts = read(folder/"stats.json")
        n = counts["positions"]
        key = meta["dataset_id"]
        if not key or key in seen or not n or n != counts["weighted_rows"]:
            raise ValueError(f"Duplicate dataset or invalid weight/count: {folder}")
        if (folder/"zobrist.bin").stat().st_size != 8*n:
            raise ValueError(f"Invalid Zobrist length: {folder}")
        seen.add(key)
        result.append((folder,n))
    if not result:
        raise ValueError("No complete V2 raw400 pools")
    return result


def rows(folder):
    with (folder/TEXT).open("rb") as text, (folder/SCORES).open("rb") as scores:
        header = scores.readline().decode().strip().split("\t")
        for line,record in itertools.zip_longest(text,scores):
            if not line or not record:
                raise ValueError("Position and score counts differ")
            row = dict(zip(header,record.decode().rstrip("\r\n").split("\t"),strict=True))
            fen,old,result = line.decode().rstrip("\r\n").split(" | ")
            if (row["fen"] != fen or row["result_white"] != result or row["stockfish_cp_white"] != old
                    or row["weight"] != "1" or mate_sign(row) is not None
                    or abs(int(row["raw_stockfish_cp_white"])) > 400):
                raise ValueError(f"Misaligned or ineligible V2 row in {folder}")
            yield fen, line, record


def identity(folder,n,engine,net,setting=None):
    hashes = {name:sha(folder/name) for name in (*FILES,"metadata.json","stats.json")}
    info = dict(version=1,source=str(folder),sourceSha256=hashes[TEXT],sourceFiles=hashes,
                lc0Sha256=sha(engine),netSha256=sha(net),nodes=100,options=OPTIONS,positions=n,
                perspective="white",blockSize=BLOCK)
    if setting:
        info.update(version=2,setting=setting["id"],nodes=setting["nodes"],
                    options=dict(OPTIONS,Backend=setting["backend"],MinibatchSize=setting["batch"]))
    return info


def changed(line,separator,index,value):
    body = line.rstrip(b"\r\n")
    fields = body.split(separator)
    fields[index] = str(value).encode("ascii")
    return separator.join(fields)+line[len(body):]


def relabel(folder,n,root,engine,net,score,setting=None):
    if setting and root.resolve() != folder.parent.parent.resolve() / ("selfplay-lc0-"+setting["id"]):
        raise ValueError("Alternate settings require an isolated output root")
    dest = root/folder.name
    if root.resolve().is_relative_to(folder.resolve()) or dest.resolve()==folder.resolve():
        raise ValueError("Output overlaps source")
    info = identity(folder,n,engine,net,setting)
    if dest.exists():
        meta = read(dest/"metadata.json")
        if (not (dest/"COMPLETE").is_file() or (dest/"INCOMPLETE").exists()
                or meta.get("lc0")!=info or meta.get("score_units")!=UNITS
                or read(dest/"stats.json")["positions"]!=n
                or any(sha(dest/k)!=meta["outputSha256"][k] for k in OUTPUTS)):
            raise ValueError(f"Existing pool differs, refusing overwrite: {dest}")
        print("Already complete",dest)
        return

    # Immutable contiguous Q blocks are the commit points. A crash can leave
    # only an uncommitted .tmp or a private assembly directory, never a prefix
    # in the public pool. Rebuild the projection in order without appending.
    pending = root/".pending"/folder.name
    pending.mkdir(parents=True,exist_ok=True)
    manifest = pending/"source.json"
    if manifest.exists():
        if read(manifest)!=info:
            raise ValueError("Source, teacher or settings changed since checkpoint")
    else:
        if any(pending.glob("q-*.json")):
            raise ValueError("Missing checkpoint identity")
        save(manifest,info)
    token = checksum(info)
    source = rows(folder)
    with tempfile.TemporaryDirectory(dir=pending) as tmp:
        new = Path(tmp)/"publish"
        new.mkdir()
        with (new/TEXT).open("xb") as text, (new/SCORES).open("xb") as scores, \
                (new/"q-white.txt").open("xb") as qfile:
            with (folder/SCORES).open("rb") as f:
                header = f.readline()
            scores.write(header)
            col = header.rstrip().split(b"\t").index(b"stockfish_cp_white")
            for start in range(0,n,BLOCK):
                batch = list(itertools.islice(source,min(BLOCK,n-start)))
                if len(batch)!=min(BLOCK,n-start):
                    raise ValueError("Short pool")
                file = pending/f"q-{start:010d}.json"
                if file.exists():
                    record = read(file)
                    values = record["q"]
                    if record["checksum"]!=checksum([token,start,values]) or len(values)!=len(batch):
                        raise ValueError(f"Damaged Q checkpoint {file}")
                else:
                    values = score([item[0] for item in batch],info["nodes"])
                    if len(values)!=len(batch):
                        raise ValueError("Incomplete lc0 response")
                    for q in values:
                        label(q)
                    save(file,dict(q=values,checksum=checksum([token,start,values])))
                for (_,line,record),q in zip(batch,values,strict=True):
                    value = label(q)
                    qfile.write(f"{q:.5f}\n".encode("ascii"))
                    text.write(changed(line,b" | ",1,value))
                    scores.write(changed(record,b"\t",col,value))
                print(folder.name,start+len(batch),"/",n,flush=True)
            if next(source,None) is not None:
                raise ValueError("Extra pool rows")
            for f in (text,scores,qfile):
                f.flush()
                os.fsync(f.fileno())
        for k in FILES[2:]:
            shutil.copyfile(folder/k,new/k)
        if identity(folder,n,engine,net,setting)!=info or not (folder/"COMPLETE").is_file() or (folder/"INCOMPLETE").exists():
            raise ValueError("Source or teacher changed while labelling")
        meta = read(folder/"metadata.json")
        meta.update(lc0=info,score_units=UNITS,relabelled_from=str(folder),
                    source_metadata_sha256=info["sourceFiles"]["metadata.json"],
                    outputSha256={k:sha(new/k) for k in OUTPUTS},
                    label_transform=dict(mode="lc0-q",input="lc0_q_white",output="leela_cp",cap=2500))
        save(new/"metadata.json",meta)
        save(new/"stats.json",dict(positions=n,weighted_rows=n,score_units=UNITS,output_path=str(dest)))
        (new/"COMPLETE").write_text("Training only. Verified lc0 Q labels.\n")
        if dest.exists():
            raise FileExistsError(dest)
        new.rename(dest)


def verify(dest,engine_sha,net_sha):
    meta = read(dest/"metadata.json")
    info = meta["lc0"]
    original = Path(info["source"])
    if (meta["score_units"]!=UNITS or info["nodes"]!=100 or info["lc0Sha256"]!=engine_sha
            or info["netSha256"]!=net_sha or info["options"]!=OPTIONS
            or original.parent.resolve()!=dest.resolve().parents[1]/"selfplay-relabel"
            or original.name!=dest.name or not (dest/"COMPLETE").is_file()
            or (dest/"INCOMPLETE").exists() or not (original/"COMPLETE").is_file()
            or (original/"INCOMPLETE").exists()):
        raise ValueError("Invalid lc0 pool identity or incomplete pool")
    if (read(original/"metadata.json")["dataset_id"]!=meta["dataset_id"]
            or info["sourceSha256"]!=info["sourceFiles"][TEXT]
            or any(sha(original/k)!=info["sourceFiles"][k] for k in (*FILES,"metadata.json","stats.json"))
            or any(sha(dest/k)!=meta["outputSha256"][k] for k in OUTPUTS)
            or any(info["sourceFiles"][k]!=meta["outputSha256"][k] for k in FILES[2:])):
        raise ValueError("Pool fingerprint mismatch")
    with (dest/"q-white.txt").open("rb") as qfile,(dest/TEXT).open("rb") as text,(dest/SCORES).open("rb") as scores:
        with (original/SCORES).open("rb") as f:
            header = f.readline()
        if scores.readline()!=header:
            raise ValueError("Changed score columns")
        col = header.rstrip().split(b"\t").index(b"stockfish_cp_white")
        count = 0
        for (_,line,record),q,actual,stored in zip(rows(original),qfile,text,scores,strict=True):
            value = label(float(q))
            if actual!=changed(line,b" | ",1,value) or stored!=changed(record,b"\t",col,value):
                raise ValueError(f"Wrong projection at row {count+1}")
            count += 1
        if count!=info["positions"] or count!=read(dest/"stats.json")["positions"]:
            raise ValueError("Row count mismatch")
    return original


if __name__=="__main__":
    import subprocess
    import sys
    from teacher import ENGINE, NET
    source = verify(Path(sys.argv[1]),ENGINE,NET)
    subprocess.run([sys.executable,str(ROOT/"datagen/check_run.py"),str(source)],check=True)
