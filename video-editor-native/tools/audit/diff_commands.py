"""Audit tool: diff TS reducer cases against Rust EditorCommand variants."""
import re, os
BASE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(BASE, "..", ".."))
TS = os.path.join(ROOT, "..", "video-editor", "src", "features", "editor", "engine", "engine-core.ts")
RS = os.path.join(ROOT, "crates", "octavius-core", "src", "commands.rs")

def snake_upper(s):
    return re.sub(r'(?<!^)(?=[A-Z])', '_', s).upper()

ts = sorted(set(re.findall(r'case "([A-Z_0-9]+)"', open(TS, encoding='utf-8').read())))
body = re.search(r'pub enum EditorCommand\s*\{(.*?)\n\}', open(RS, encoding='utf-8').read(), re.S).group(1)
rs = []
for line in body.splitlines():
    m = re.match(r'^\s{4}([A-Z][A-Za-z0-9]*)', line)
    if m:
        rs.append(m.group(1))
rsu = {snake_upper(v): v for v in rs}
missing = [c for c in ts if c not in rsu]
print(f"TS reducer cases : {len(ts)}")
print(f"Rust variants    : {len(rs)}")
print(f"TS cases with no Rust variant ({len(missing)}): {missing}")
