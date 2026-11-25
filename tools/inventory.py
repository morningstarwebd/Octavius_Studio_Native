#!/usr/bin/env python3
"""Inventory helper: donor impl evidence per missing-adoptable effect,
transition impl evidence, audio coverage. Run from repo root: py tools/inventory.py"""
import re
import json
from pathlib import Path
from collections import Counter

ROOT = Path(__file__).resolve().parent.parent
FC = ROOT / "filmcraft-main"


def read(p):
    return p.read_text(encoding="utf-8", errors="replace")


fx = read(FC / "crates/render/src/effects.rs")
vfx = read(FC / "crates/render/src/vfx/mod.rs")
gpufx = read(FC / "crates/render/src/gpufx.rs")
def arm_ids(src):
    ids = set()
    for line in src.splitlines():
        if "=>" in line:
            ids.update(re.findall(r'"([a-z0-9_]+)"', line))
    return ids

fx_arms = arm_ids(fx)
vfx_arms = arm_ids(vfx)
gpu_seg = gpufx[gpufx.find("GPU_EFFECTS"):gpufx.find("GPU_EFFECTS") + 4000] if "GPU_EFFECTS" in gpufx else ""
gpu_ids = set(re.findall(r'"([a-z0-9_]+)"', gpu_seg))

d = json.load(open(ROOT / "docs/20_SUBSYSTEM_SPECS/integration/DONOR_MATRIX.json"))
print("=== MISSING EFFECTS x DONOR IMPL EVIDENCE ===")
buckets = Counter()
for r in d["effects"]:
    if r["status"] != "missing-adoptable":
        continue
    did = r["donor_id"]
    ev = []
    if did in fx_arms:
        ev.append("fx-arm")
    if did in vfx_arms:
        ev.append("vfx-arm")
    if did in gpu_ids:
        ev.append("gpu-eval")
    if did.startswith("vr_") and "immersive::apply" in vfx:
        ev.append("vr-arm")
    tag = "+".join(ev) if ev else "NO-IMPL-FOUND"
    buckets[tag] += 1
    print(f"{did} | {r['donor_cat']} | {tag}")
print(buckets)

print()
print("=== TRANSITIONS: donor defs vs impl fns vs host ===")
vtr = read(FC / "crates/project/src/vtransition.rs")
tr_defs = re.findall(r'\btr\(\s*"([a-z0-9_]+)"', vtr)
trans_dir = FC / "crates/render/src/transitions"
trans_src = "\n".join(read(p) for p in sorted(trans_dir.glob("*.rs"))) if trans_dir.exists() else ""
impl_fns = set(re.findall(r'pub fn ([a-z0-9_]+)', trans_src))
host_tr = read(ROOT / "rust/engine/crates/octavius-core/src/transitions_registry.rs")
host_kinds = set(re.findall(r'kind:\s*"([^"]+)"', host_tr))
no_impl = []
for did in sorted(set(tr_defs)):
    hk = did.replace("_", "-")
    has_impl = did in impl_fns or hk in impl_fns or did in trans_src
    in_host = hk in host_kinds or did in host_kinds
    if not in_host:
        no_impl.append((did, has_impl))
print(f"donor tr defs: {len(set(tr_defs))}, host kinds: {len(host_kinds)}, missing: {len(no_impl)}")
for did, has_impl in no_impl:
    print(f"  {did} | impl:{has_impl}")

print()
print("=== AUDIO: donor ops vs host registry ===")
try:
    audio_rs = read(FC / "crates/project/src/effect/audio.rs")
    audio_defs = re.findall(r'\baudio\(\s*"([a-z0-9_]+)"', audio_rs)
except FileNotFoundError:
    audio_defs = []
host_ar = read(ROOT / "rust/engine/crates/octavius-core/src/audio_registry.rs")
host_ak = set(re.findall(r'kind:\s*"([^"]+)"', host_ar))
dsp_dir = FC / "crates/audio-dsp/src"
dsp_src = ""
if dsp_dir.exists():
    for p in sorted(dsp_dir.rglob("*.rs")):
        dsp_src += read(p) + "\n"
dsp_structs = set(re.findall(r'pub struct ([A-Za-z0-9_]+)', dsp_src))
missing_ax = []
for did in sorted(set(audio_defs)):
    hk = did.replace("_", "-")
    in_host = hk in host_ak or did in host_ak
    if not in_host:
        missing_ax.append(did)
print(f"donor audio defs: {len(set(audio_defs))}, host kinds: {len(host_ak)}, missing: {len(missing_ax)}")
print("missing:", missing_ax)
print(f"dsp structs in donor ({len(dsp_structs)}):", sorted(dsp_structs)[:40])
