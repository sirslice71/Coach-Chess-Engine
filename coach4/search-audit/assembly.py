"""Read-only disassembly of the actual ThinLTO executable, not pre-LTO library IR."""
import json,os,re,shutil,subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[2]
out=root/"search-audit-results";out.mkdir(exist_ok=True)
target=out/"target-candidate"
exe=target/"release"/"coach2-uci"
if not exe.exists():
    subprocess.run(["cargo","build","--release","--locked","--manifest-path",str(root/"coach3/Cargo.toml"),
        "--features","coach4-nnue","--bin","coach2-uci","--target-dir",str(target)],check=True,
        env={**os.environ,"RUSTFLAGS":"-C target-cpu=x86-64-v3"})
objdump=shutil.which("objdump")
assert objdump,"objdump is required for actual post-LTO instruction evidence"
data=subprocess.check_output([objdump,"-C","-d","--no-show-raw-insn",str(exe)],text=True)
headers=list(re.finditer(r"(?m)^[0-9a-f]+ <([^>]+)>:",data))
sections={}
for i,match in enumerate(headers):
    name=match.group(1)
    if "coach_engine::" not in name:
        continue
    block=data[match.start():headers[i+1].start() if i+1<len(headers) else len(data)]
    instructions=re.findall(r"(?m)^\s*[0-9a-f]+:\s+([a-z][a-z0-9]+)\s+([^\n]*)",block)
    # ThinLTO can inline the accumulator into Pos::make/Search. Retain those
    # word-add/sub functions too, rather than mistaking a missing symbol for no SIMD.
    nnue="coach_engine::nnue::" in name
    word_ops=any(op in ("vpaddw","vpsubw") for op,args in instructions)
    if not nnue and not word_ops:
        continue
    vector=sorted({op for op,args in instructions if op.startswith("v")})
    ymm=sorted({op for op,args in instructions if "%ymm" in args})
    sections[name]=dict(instructions=vector,ymmInstructions=ymm,assembly=block)
assert sections,"No demangled NNUE functions found in actual executable"
summary={k:{field:v[field] for field in ("instructions","ymmInstructions")} for k,v in sections.items()}
(out/"nnue-assembly.json").write_text(json.dumps(summary,indent=2))
(out/"nnue-assembly.txt").write_text("\n\n".join(v["assembly"] for v in sections.values()))
print("NNUE_ASSEMBLY "+json.dumps(summary))

