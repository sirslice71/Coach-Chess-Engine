"""Read-only compiler evidence from existing NNUE code; no searches or source edits."""
import json,os,re,subprocess
from pathlib import Path
root=Path(__file__).resolve().parents[2]
out=root/"search-audit-results";out.mkdir(exist_ok=True)
target=out/"assembly-target"
subprocess.run(["cargo","rustc","--release","--locked","--manifest-path",str(root/"coach3/Cargo.toml"),
    "--features","coach4-nnue","--lib","--target-dir",str(target),"--","--emit=asm"],check=True,
    env={**os.environ,"RUSTFLAGS":"-C target-cpu=x86-64-v3"})
sections={}
paths=list(target.rglob("*.s"))
for path in paths:
    data=path.read_text()
    # Accept Rust v0 symbols as well as legacy mangling.
    for match in re.finditer(r"(?m)^([^\s:]*?(?:Network[^\s:]*evaluate|NnueStack[^\s:]*push_update)[^\s:]*):",data):
        end=data.find(".Lfunc_end",match.end())
        block=data[match.start():end if end>=0 else None]
        ops=sorted(set(re.findall(r"(?m)^\s+(v[a-z0-9]+)\s",block)))
        sections[match.group(1)]=dict(instructions=ops,assembly=block)
assert sections,"No NNUE assembly blocks found in: "+str(paths)
(out/"nnue-assembly.json").write_text(json.dumps({k:{"instructions":v["instructions"]} for k,v in sections.items()},indent=2))
(out/"nnue-assembly.txt").write_text("\n\n".join(v["assembly"] for v in sections.values()))
print("NNUE_ASSEMBLY "+json.dumps({k:v["instructions"] for k,v in sections.items()}))

