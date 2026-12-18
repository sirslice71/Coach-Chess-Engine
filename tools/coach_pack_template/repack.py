"""Template-only overlays and forced SPRT smoke. Never rebuild engines or start production matches."""
import hashlib, io, json, re, shutil, subprocess, sys, urllib.request, zipfile
from pathlib import Path
ROOT=Path.cwd();HERE=ROOT/"tools/coach_pack_template";OUT=ROOT/"sprt-artifacts";OUT.mkdir(exist_ok=True)
def run(args,**kw):return subprocess.run(args,check=True,**kw)
def sha(b):return hashlib.sha256(b).hexdigest()
def dump(p,v):p.write_text(json.dumps(v,indent=2)+"\n")
def inner(root,name,expected):
    p=next((ROOT/root).rglob(name));data=p.read_bytes();assert sha(data)==expected
    with zipfile.ZipFile(io.BytesIO(data)) as z:return {n:z.read(n) for n in z.namelist()}
def convert_files(label,files,config):
    manifest=json.loads(files["MANIFEST.json"])
    for key in ["candidate","control"]:
        assert sha(files[manifest[key]["file"]])==manifest[key]["sha256"]
    files={n:v for n,v in files.items() if not n.lower().endswith((".ps1",".cmd"))}
    files["run_pack.ps1"]=(HERE/"run_pack.ps1").read_bytes()
    files["PackSprt.psm1"]=(HERE/"PackSprt.psm1").read_bytes()
    manifest["sprtPack"]=config
    manifest["sprtPolicy"]={"alpha":0.05,"beta":0.05,"elo0":0,"elo1":{"10+0.1":5,"60+0.6":3},
      "model":"logistic","pentanomial":True,"capGames":1500,"release":"Full1500 and computed W+D/2>750, not early SPRT PASS",
      "nativeVersion":"fastchess v1.8.3-alpha, machine finish events required"}
    for tc,suffix in [("10+0.1","10s"),("60+0.6","60s")]:
        if tc not in config["clocks"]:continue
        files["RUN_"+label.upper()+"_SPRT_"+suffix+".cmd"]=('@echo off\r\ncd /d "%~dp0"\r\npowershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_pack.ps1" -TC "'+tc+'" -Concurrency 18\r\npause\r\n').encode()
    files["RUN_CONFIRM_1500_60s.cmd"]=b'@echo off\r\ncd /d "%~dp0"\r\npowershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_pack.ps1" -TC "60+0.6" -Concurrency 18 -FullRun\r\npause\r\n'
    manifest["status"]="SPRT template overlay only; original engines unchanged; no production games started"
    files["MANIFEST.json"]=(json.dumps(manifest,indent=2)+"\n").encode()
    files["SPRT-README.md"]=f"""# {label} SPRT overlay, NOT a release
Same frozen candidate/control engine bytes, unchanged. No old run/result is modified.
Use a FRESH extraction folder. Main match dirs end in _sprt; full confirmations in _fixed1500.
Production: paired8moves_v3, Hash16,18concurrent, rounds750/games2 cap1500.
10+0.1 hypotheses [0,5] logistic Elo;60+0.6 [0,3]; alpha=beta=0.05, -report penta=true.
fastchess model=logistic specifies Elo scale; penta=true selects pentanomial likelihood.
Not model=pentanomial (invalid native syntax). Native finish events decide H1/H0, NOT rounded LLR/text.
PASS=H1, REJECT=H0, INCONCLUSIVE=cap without boundary. Interrupted is not a verdict.
Narrow3-5Elo hypotheses will often be inconclusive at1500. Do not convert a cap>50% to SPRT PASS.
SPRT PASS is NOT release permission: publisher still requires full1500 computed W+D/2>750 and Sir approval.
RUN_CONFIRM_1500_60s.cmd disables SPRT for a separately declared full confirmation; don't continue a stopped SPRT.
Same lookups, clock precheck, manual Enter, book/engine SHA validation and resume. Finished runs cannot resume.
Unique NDJSON per invocation: native -events is not saved in fastchess config; this wrapper restores it on resume.
G2 overlay is for a NEW60s retest; original10s48.8% data is retained separately. Never retrofit an active run.
The shared template also lives in tools/coach_pack_template; future builders call install_template().
Use pinned fastchess v1.8.3-alpha exe SHA a7aa6762058e1f699809e9f3d1a35b609e90dbb2c3dde32d99099d641780eb9b.
No real1500-game run, tags, releases or published kit edits.
""".encode()
    files["README.md"]=files["SPRT-README.md"]
    return files,manifest
def install_template(folder,label,config):
    files={p.name:p.read_bytes() for p in folder.iterdir() if p.is_file()}
    converted,_=convert_files(label,files,config)
    for p in folder.iterdir():
        if p.is_file() and p.name not in converted:p.unlink()
    for name,data in converted.items():(folder/name).write_bytes(data)
def repackage(label,files,config):
    files,manifest=convert_files(label,files,config)
    target=OUT/(label+"-sprt-pack.zip")
    with zipfile.ZipFile(target,"w",zipfile.ZIP_DEFLATED) as z:
        for n,b in files.items():z.writestr(n,b)
    return {"label":label,"file":target.name,"sha256":sha(target.read_bytes()),
      "candidateSha256":manifest["candidate"]["sha256"],"controlSha256":manifest["control"]["sha256"]}
def overlays():
    clock=inner("clock-source","coach32-clocklead-pack.zip","3a71f32d531bd21645d21a9fda3451ceb1317405127cbfdb99c3004ac1ff6063")
    g2=inner("g2-source","coach32-g2-10s-pack.zip","f46570427edc247e19d42d2e3e8808dcd352372ead251af97b9fd46d029d3c11")
    cfg={"candidateName":"Coach3.2-ClockLead","controlName":"Coach3.1.0","candidateOptions":"ClockLeadExtension=true;TimeManagerV2=false;KingSafety=true",
         "controlOptions":"TimeManagerV2=false;KingSafety=true","tag":"clocklead_vs_31","clocks":["10+0.1","60+0.6"]}
    a=repackage("clocklead",clock,cfg)
    b=repackage("g2",g2,{**cfg,"candidateName":"Coach3.2-G2-on-RC","controlName":"Coach3.1-RC","candidateOptions":"TimeManagerV2=false;KingSafety=true","tag":"g2_retest_vs_rc","clocks":["60+0.6"]})
    dump(OUT/"overlays.json",{"overlays":[a,b],"rebuiltEngines":0,"productionGamesStarted":0})
    print("SPRT_OVERLAYS "+json.dumps({"overlays":[a,b],"rebuiltEngines":0,"productionGamesStarted":0}),flush=True)
if __name__=="__main__":overlays()
