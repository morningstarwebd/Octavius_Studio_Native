#!/usr/bin/env python3
"""Post-move verification: dangling imports, git reconciliation, empty dirs."""
import json, os, re, subprocess, sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SPEC = re.compile(r"""(?:import|from|require\(|import\()\s*[(]?\s*["'](\.[^"']+)["']""")

moved = [json.loads(l) for l in open(os.path.join(REPO, "tools/dead-code-removal/manifest-phase1.jsonl"), encoding="utf-8")]
moved_set = {e["path"] for e in moved}

# 1. dangling relative imports in editor-ui/src pointing at moved files
dangling = []
for dp, ds, fs in os.walk(os.path.join(REPO, "apps/editor-ui/src")):
    ds[:] = [d for d in ds if d != "node_modules"]
    for f in fs:
        if not f.endswith((".ts", ".tsx")):
            continue
        p = os.path.join(dp, f)
        rp = os.path.relpath(p, REPO).replace("\\", "/")
        for i, ln in enumerate(open(p, encoding="utf-8", errors="ignore").read().splitlines(), 1):
            if ln.strip().startswith("//"):
                continue
            for s in SPEC.findall(ln):
                t = os.path.normpath(os.path.join(dp, s)).replace("\\", "/")
                t = os.path.relpath(t, REPO).replace("\\", "/")
                for cand in (t + ".ts", t + ".tsx", t + ".d.ts", t + "/index.ts", t + "/index.tsx", t):
                    if cand in moved_set:
                        dangling.append(f"{rp}:{i} -> {s}")
                        break
print(f"DANGLING relative imports to moved files: {len(dangling)}")
for d in dangling[:20]:
    print(" ", d)

# 2. git reconciliation: tracked manifest files must be deleted on disk; list them
tracked = set(subprocess.run(["git", "ls-files"], cwd=REPO, capture_output=True, text=True).stdout.splitlines())
tracked_moved = [e["path"] for e in moved if e["path"] in tracked]
still_present = [p for p in tracked_moved if os.path.exists(os.path.join(REPO, p))]
print(f"TRACKED files moved: {len(tracked_moved)}; still present on disk: {len(still_present)}")

# 3. allowlist kept
for keep in ("apps/editor-ui/src/features/editor/panels/color-workspace/blend-modes.ts",
             "apps/editor-ui/src/features/editor/panels/audio-workspace/audio-editor-store.ts"):
    print(f"ALLOWLIST {'OK' if os.path.exists(os.path.join(REPO, keep)) else 'MISSING!'} {keep}")

# 4. prune empty dir skeletons under fully-moved tree roots
pruned = 0
for root in ("filmcraft-main", "Trimora_v2", "Octavius-Audio-Lab-main", "graft", "dev"):
    base = os.path.join(REPO, root)
    if not os.path.isdir(base):
        continue
    for dp, ds, fs in os.walk(base, topdown=False):
        if not os.listdir(dp):
            os.rmdir(dp); pruned += 1
print(f"EMPTY dirs pruned: {pruned}")

ok = not dangling and not still_present
print("VERIFY:", "PASS" if ok else "FAIL")
sys.exit(0 if ok else 1)
