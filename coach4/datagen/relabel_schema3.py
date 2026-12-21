"""Offline schema-3 label rewrite into a NEW training-only folder. No SF process."""
import argparse,contextlib,csv,hashlib,json,math,os,shutil,time
from pathlib import Path
from check_run import validate
from label_transforms import RAW_UNITS,raw_spec,specification,value as label_value,chance as target_chance,mate_sign
from relabel_statistics import Statistics,render as render_statistics
from relabel_self_check import verify as verify_relabel
from leela_scale_audit import round_away
@contextlib.contextmanager
def source_lock(folder):
    with (folder/".datagen.lock").open("r+b") as handle:
        if os.name=="nt":
            import msvcrt
            msvcrt.locking(handle.fileno(),msvcrt.LK_NBLCK,1)
        else:
            import fcntl
            fcntl.flock(handle.fileno(),fcntl.LOCK_EX|fcntl.LOCK_NB)
        try:yield handle
        finally:
            if os.name=="nt":
                handle.seek(0);msvcrt.locking(handle.fileno(),msvcrt.LK_UNLCK,1)
            else:fcntl.flock(handle.fileno(),fcntl.LOCK_UN)
def mapped(w,d,l,scale):
    if min(w,d,l)<0 or w+d+l!=1000:raise ValueError("Invalid stored WDL")
    p=(w+d/2)/1000
    return 1000 if p==1 else -1000 if p==0 else max(-1000,min(1000,round_away(400*scale*math.log(p/(1-p)))))
def rewrite(source,out,scale=None,stockfish=None,raw_cp_scale=None,raw_cp_map=None,label_cap=None,uniform_weight=False,max_abs_raw=None):
    if max_abs_raw is not None and (type(max_abs_raw) is not int or max_abs_raw<0):raise ValueError('--max-abs-raw must be a nonnegative integer')
    if scale is not None and (raw_cp_scale is not None or raw_cp_map is not None):
        raise ValueError("Choose --label-scale OR --raw-cp-scale OR --raw-cp-map")
    if scale is None:
        transform=raw_spec(raw_cp_scale,raw_cp_map,2500 if label_cap is None else label_cap)
    else:
        if not math.isfinite(scale) or not 0.01<=scale<=100:raise ValueError("label scale must be 0.01..100")
        if label_cap not in (None,1000):raise ValueError("--label-cap applies only to raw cp mode")
        transform=None
    source=Path(source).resolve();out=Path(out).resolve()
    if out.is_relative_to(source) or source.is_relative_to(out):raise ValueError("Output must be separate from source")
    if out.exists():raise ValueError("Output already exists; never overwritten")
    start=time.perf_counter()
    with source_lock(source) as lock_handle:
        before=folder_hashes(source,lock_handle)
        validate(source,stockfish,allow_source_mates=transform is not None) # No SF process.
        meta=json.loads((source/"metadata.json").read_text())
        stats=json.loads((source/"stats.json").read_text())
        checkpoint=json.loads((source/"checkpoint.json").read_text())
        meta["policy"]["label_scale"]=scale if transform is None else 1.0
        if transform is not None:
            meta["score_units"]=RAW_UNITS;meta["label_transform"]=transform
        else:
            from label_transforms import WDL_UNITS
            meta["score_units"]=WDL_UNITS;meta.pop("label_transform",None)
        if uniform_weight:meta["policy"]["weight_disagreement"]=False
        meta["uniform_weight"]=bool(uniform_weight)
        if max_abs_raw is not None:meta["row_filter"]={"max_abs_raw":max_abs_raw,"mates_excluded":True}
        else:meta.pop("row_filter",None)
        meta["relabelled_training_only"]=True
        meta["relabelled_from"]=str(source)
        meta["source_metadata_sha256"]=hashlib.sha256((source/"metadata.json").read_bytes()).hexdigest()
        out.mkdir(parents=True,exist_ok=False)
        (out/"INCOMPLETE").write_text("Relabel in progress; no training.\n")
        (out/"metadata.json").write_text(json.dumps(meta,indent=2))
        for name in ("net.snapshot.bin","book.snapshot.uci","games-00.tsv"):
            shutil.copyfile(source/name,out/name)
        (out/".datagen.lock").touch()
        histogram=[0]*5;positions=weighted=source_rows=dropped=mates_dropped=0
        spec=specification(meta)
        chance=lambda cp:target_chance(cp,spec)
        diagnostics=Statistics(spec["cap"])
        with (source/"scores-00.tsv").open(newline="") as original,(out/"scores-00.tsv").open("w",newline="") as revised,(out/"positions-00.txt").open("w",newline="") as text,(source/"zobrist.bin").open("rb") as old_keys,(out/"zobrist.bin").open("wb") as new_keys:
            reader=csv.DictReader(original,delimiter="\t")
            writer=csv.DictWriter(revised,fieldnames=reader.fieldnames,delimiter="\t",lineterminator="\n")
            writer.writeheader()
            for row in reader:
                source_rows+=1
                key=old_keys.read(8)
                if len(key)!=8:raise ValueError("Source Zobrist rows are short")
                mate=mate_sign(row)
                if max_abs_raw is not None and (mate is not None or abs(int(row["raw_stockfish_cp_white"]))>max_abs_raw):
                    dropped+=1;mates_dropped+=mate is not None
                    continue
                new_keys.write(key)
                value=label_value(row,spec)
                delta=100*abs(chance(int(row["coach_cp_white"]))-chance(value))
                weight=2 if meta["policy"]["weight_disagreement"] and delta>meta["policy"]["disagreement_wdl"] else 1
                row["stockfish_cp_white"]=str(value);row["weight"]=str(weight)
                row["disagreement_points"]=f"{delta:.9f}"
                writer.writerow(row)
                for _ in range(weight):text.write(f'{row["fen"]} | {value} | {row["result_white"]}\n')
                diagnostics.add(row,value,weight)
                positions+=1;weighted+=weight
                if positions%100000==0:print(f"RELABEL_PROGRESS rows={positions} elapsed={time.perf_counter()-start:.1f}s",flush=True)
                histogram[next((i for i,cap in enumerate((5,10,20,40)) if delta<=cap),4)]+=1
            if old_keys.read(1):raise ValueError("Source Zobrist rows are long")
        original_positions=stats["positions"]
        for counts in (checkpoint["counts"],stats):
            counts["positions"]=positions
            counts["weighted_rows"]=weighted
            counts["histogram_points_0_5_5_10_10_20_20_40_40_100"]=histogram
        if source_rows!=original_positions:raise ValueError("Source position count changed during rewrite")
        if max_abs_raw is not None:
            meta["row_filter"].update(source_rows=source_rows,rows_kept=positions,rows_dropped=dropped,mates_dropped=mates_dropped)
        (out/"metadata.json").write_text(json.dumps(meta,indent=2))
        stats["source_positions_per_hour"]=stats.get("positions_per_hour")
        if stats.get("hours"):stats["positions_per_hour"]=positions/stats["hours"]
        self_check=verify_relabel(source,out,spec,meta["policy"],positions,raw_cp_map,max_abs_raw=max_abs_raw)
        (out/"SELF-CHECK.json").write_text(json.dumps(self_check,indent=2))
        diagnostic_report=diagnostics.report()
        stats["self_check"]=self_check
        stats["row_filter"]=meta.get("row_filter")
        (out/"RELABEL-STATS.json").write_text(json.dumps(diagnostic_report,indent=2))
        (out/"RELABEL-STATS.txt").write_text(render_statistics(diagnostic_report))
        stats["relabel_diagnostics"]=diagnostic_report
        stats["uniform_weight"]=bool(uniform_weight)
        stats["source_files_sha256"]=before
        stats["output_path"]=str(out);stats["label_scale"]=meta["policy"]["label_scale"]
        stats["score_units"]=meta["score_units"]
        if transform is not None:stats["label_transform"]=transform
        else:stats.pop("label_transform",None)
        stats["source_session"]=stats.pop("session",None);stats["session"]=None
        stats["relabelled_training_only"]=True;stats["relabel_seconds"]=time.perf_counter()-start
        checkpoint["lengths"]=[(out/p).stat().st_size for p in ("positions-00.txt","scores-00.tsv","games-00.tsv","zobrist.bin")]
        (out/"checkpoint.json").write_text(json.dumps(checkpoint,indent=2))
        (out/"stats.json").write_text(json.dumps(stats,indent=2))
        summary=(f"Status: COMPLETE\nTraining only: true\nSource: {source}\nOutput: {out}\n"
            f"Max absolute raw filter: {max_abs_raw}\nRows kept: {positions}\nRows dropped: {dropped}\nMates dropped: {mates_dropped}\nLabel source: {meta['score_units']}\nTransform: {spec}\nHOLD TRAINING: calibration not approved\nLabel scale: {meta['policy']['label_scale']}\nPositions: {positions}\nWeighted rows: {weighted}\n"
            f"Share at label cap: {diagnostic_report['share_at_cap']:.6%}\nShare with weight 2: {diagnostic_report['share_weight_2']:.6%}\nSelf-check: PASS ({self_check['checked']} random rows)\nUniform weights: {bool(uniform_weight)}\nGames: {stats['games']}\nGeneration hours: {stats.get('hours')}\nPositions/hour: {stats.get('positions_per_hour')}\n"
            f"Win-chance histogram: {histogram}\nNet SHA-256: {meta['net_sha256']}\n"
            f"Stockfish: {meta['stockfish_name']}\nStockfish SHA-256: {meta['stockfish_sha256']}\nPGN: {stats.get('pgn_path')}\n")
        (out/"RUN-SUMMARY.txt").write_text(summary)
        for file in out.iterdir():
            if file.is_file():
                with file.open("r+b") as handle:os.fsync(handle.fileno())
        (out/"COMPLETE").write_text("Offline relabel; training-only, no new Stockfish searches.\n")
        (out/"INCOMPLETE").unlink()
        try:
            checked=validate(out,stockfish)
            after=folder_hashes(source,lock_handle)
            if before!=after:raise ValueError("Source folder changed during relabel")
        except BaseException:
            (out/"INCOMPLETE").write_text("Final validation failed; do not train.\n")
            (out/"COMPLETE").unlink(missing_ok=True)
            raise
        print(checked)
        print("Source folder byte-unchanged: PASS")
        print(f"Relabel self-check: PASS ({self_check['checked']} random rows; 0 Stockfish calls)")
        print(render_statistics(diagnostic_report),flush=True)
        return dict(source=str(source),output=str(out),label_scale=meta["policy"]["label_scale"],label_transform=spec,positions=positions,
                    weighted_rows=weighted,stockfish_searches=0,training_only=True,source_byte_unchanged=True,
                    uniform_weight=bool(uniform_weight),max_abs_raw=max_abs_raw,rows_kept=positions,rows_dropped=dropped,self_check=self_check,share_at_cap=diagnostic_report["share_at_cap"],share_weight_2=diagnostic_report["share_weight_2"])
def folder_hashes(folder,lock_handle=None):
    result={}
    for path in sorted(folder.rglob("*")):
        if not path.is_file():continue
        h=hashlib.sha256()
        if path==folder/".datagen.lock" and lock_handle is not None:
            # Windows mandatory byte locks reject a second handle, even here.
            offset=lock_handle.tell()
            try:
                lock_handle.seek(0)
                for chunk in iter(lambda:lock_handle.read(1024*1024),b""):h.update(chunk)
            finally:lock_handle.seek(offset)
        else:
            with path.open("rb") as source:
                for chunk in iter(lambda:source.read(1024*1024),b""):h.update(chunk)
        result[str(path.relative_to(folder))]=h.hexdigest()
    return result
def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--source",type=Path,required=True);ap.add_argument("--out",type=Path,required=True)
    choice=ap.add_mutually_exclusive_group(required=True)
    choice.add_argument("--label-scale",type=float)
    choice.add_argument("--raw-cp-scale",type=float)
    choice.add_argument("--raw-cp-map",type=Path)
    ap.add_argument("--label-cap",type=int,help="Raw modes default 2500; WDL mode fixed 1000")
    ap.add_argument("--max-abs-raw",type=int)
    ap.add_argument("--uniform-weight",action="store_true");ap.add_argument("--stockfish")
    a=ap.parse_args();print(json.dumps(rewrite(a.source,a.out,a.label_scale,a.stockfish,
        a.raw_cp_scale,a.raw_cp_map,a.label_cap,a.uniform_weight,a.max_abs_raw),indent=2))
if __name__=="__main__":main()
