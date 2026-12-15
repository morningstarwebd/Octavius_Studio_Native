#!/usr/bin/env python3
"""Strict, manifest-driven dead-code quarantine for Octavius Studio.

Safety contract:
- DEFAULT IS DRY-RUN. Nothing moves without --apply + --confirm <token>.
- NEVER hard-deletes: --apply MOVES targets to a quarantine dir OUTSIDE the repo.
  Purging the quarantine is a separate manual step after review.
- Every file is SHA-256 hashed into the manifest. --apply re-hashes ALL targets
  first and aborts (moving nothing) if any hash/size changed since the manifest.
- TS candidates are importer-checked at manifest build: a candidate with any
  importer outside the target set (src/tests/connector) is BLOCKED, not moved.
- --restore LOG moves everything back from a move log.
"""
import argparse, hashlib, json, os, re, shutil, sys, datetime

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SKIP_DIRS = {"node_modules", "target", ".git", ".next", "dist", "__pycache__"}
ALLOWLIST_IN_TREES = {
    "apps/editor-ui/src/features/editor/panels/color-workspace/blend-modes.ts",
    "apps/editor-ui/src/features/editor/panels/audio-workspace/audio-editor-store.ts",
}
# (path, category, reason) -- phase 1: pure moves, no code surgery needed (except
# the 3 workspace-member lines listed in REQUIRED_EDITS, applied separately).
TREES = [
    ("filmcraft-main", "donor-tree", "Upstream filmcraft snapshot; ported, 0 identical files in prod, gitignored"),
    ("Trimora_v2", "donor-tree", "Python Trimora original; ported to octavius-clipping, gitignored"),
    ("Octavius-Audio-Lab-main", "donor-tree", "Standalone Audio Lab app; vendored copy under rust/engine is the prod one, UNTRACKED here"),
    ("graft", "generated-tree", "Regenerable symbol-graph mirror, gitignored"),
    ("dev", "junk", "Windows >/dev/null git-hook accident stubs, tracked"),
    ("native/cef-host", "superseded", "CEF host POC; prod browser is WebView2+CDP, tracked"),
    ("apps/editor-ui/src/features/editor/control-item-horizontal", "dead-ui", "Admitted unmounted at editor.tsx:393-395"),
    ("rust/engine/crates/octavius-compat", "dead-crate", "Zero repo-wide use hits; only its own tests call it"),
    ("rust/engine/crates/octavius-audio-session", "dead-crate", "No prod Cargo dependent; only its own tests"),
    ("rust/engine/crates/octavius-plugins", "dead-crate", "Sole dependent is dead octavius-audio-session"),
]
DEAD_TREES = [  # per-file, minus ALLOWLIST_IN_TREES; each file importer-checked
    "apps/editor-ui/src/features/editor/panels/color-workspace",
    "apps/editor-ui/src/features/editor/panels/audio-workspace",
]
FILES = [
    ("apps/editor-ui/src/features/editor/panels/color-workspace.tsx", "dead-workspace-shell", "Never imported; editor.tsx:343 forces edit workspace"),
    ("apps/editor-ui/src/features/editor/panels/audio-workspace.tsx", "dead-workspace-shell", "Never imported; editor.tsx:343 forces edit workspace"),
    ("apps/editor-ui/src/features/editor/panels/agenting-workspace.tsx", "dead-workspace-shell", "Never imported; duplicates live ai-panel"),
    ("apps/editor-ui/src/features/editor/engine/legacy-state-adapter.ts", "dead-compat", "Only reference is a commented-out import at engine/index.ts:101"),
    ("apps/editor-ui/src/store/use-scene-store.ts", "dead-stub", "Deprecated no-op store, zero callers"),
    ("apps/editor-ui/src/features/editor/mock.ts", "dead-stub", "Hardcoded legacy object, zero importers"),
    ("apps/editor-ui/src/features/editor/history/history-graph-tab.tsx", "superseded", "Superseded inline in live history-workspace-modal.tsx"),
    ("apps/editor-ui/src/features/editor/history/history-versions-tab.tsx", "superseded", "Superseded inline in live history-workspace-modal.tsx"),
    ("apps/editor-ui/src/features/editor/panels/preview-performance-panel.tsx", "dead-ui", "Zero importers"),
    ("apps/editor-ui/src/features/editor/data/effect-capability-manifest.ts", "dead-data", "Zero src importers (test-only ref checked by scanner)"),
    ("apps/editor-ui/src/features/editor/captions/word-identity.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/scene/droppable.tsx", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/hooks/use-tool-behavior.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/data/language.ts", "dead-data", "Zero importers"),
    ("apps/editor-ui/src/features/editor/timeline-toolbar.tsx", "dead-ui", "Zero importers"),
    ("apps/editor-ui/src/features/editor/panels/audio-meters-panel.tsx", "dead-ui", "Zero importers"),
    ("apps/editor-ui/src/features/editor/panels/caption-review-panel.tsx", "dead-ui", "Zero importers"),
    ("apps/editor-ui/src/utils/upload-service.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/hooks/use-auto-caption.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/browser-agent/grouping.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/bridge/native-drop-client.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/bridge/native-cache-client.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/panels/components/audio-fx/audio-effect-expanded-editor.tsx", "dead-ui", "Zero importers"),
    ("apps/editor-ui/src/features/editor/store/use-folder.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/hooks/useRippleDelete.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/utils/thumbnail-cache.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/utils/frames.ts", "dead-code", "Zero importers"),
    ("apps/editor-ui/src/features/editor/menu-list.tsx", "dead-ui", "Abandoned list component, zero importers"),
    ("apps/editor-ui/src/features/editor/menu-list-horizontal.tsx", "dead-ui", "Abandoned list component, zero importers"),
    ("apps/editor-ui/src/features/editor/control-list.tsx", "dead-ui", "Abandoned list component, zero importers"),
]
REQUIRED_EDITS = [
    "rust/engine/Cargo.toml: remove members crates/octavius-compat, crates/octavius-audio-session, crates/octavius-plugins (lines ~10,19,30 at audit time)",
]
DEFERRED_PHASE2 = [  # need code surgery + compile gates; NOT touched by this script
    "rust/engine/crates/craft-media, craft-xml, craft-audio codecs (keep WAV+AudioBuffer)",
    "rust/export/crates/h264enc + bitstream + h264-backend (keep ffmpeg libx264 path)",
    "rust/export/crates/effects registry/definitions (keep blur.rs, color_matrix.rs)",
    "rust/engine/crates/octavius-audio-transit + commands/transit.rs (needs Tauri Cargo/mod/app edits)",
    "rust/engine/crates/octavius-core fonts_registry/families (11,280 lines; needs fonts.rs edits)",
    "apps/editor-ui/src/features/editor/data/fonts/*.ts -> single JSON catalog",
    "TS reducer.ts mirror + 30 facade-bypass dispatch sites (highest correctness item)",
    "apps/editor-ui app/api routes (fetched by web hooks; needs native-command reroute decision)",
    "apps/native-gpui shell + desktop browser-agent subsystem (product decisions)",
    "VCS schema tables + adapter diff/merge layer; Value-typed model maps",
]
SCAN_ROOTS = ["apps/editor-ui/src", "apps/editor-ui/tests", "connector/src"]


def rel(p):
    return os.path.relpath(p, REPO).replace("\\", "/")


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def count_lines(p):
    n = 0
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            n += chunk.count(b"\n")
    return n


def walk_files(root):
    out = []
    for dp, ds, fs in os.walk(root):
        ds[:] = [d for d in ds if d not in SKIP_DIRS]
        for fn in fs:
            out.append(os.path.join(dp, fn))
    return sorted(out)


def stem_of(p):
    b = os.path.basename(p)
    for suf in (".d.ts", ".tsx", ".ts", ".rs", ".css"):
        if b.endswith(suf):
            return b[: -len(suf)]
    return os.path.splitext(b)[0]


GENERIC_STEM_VERIFIED = {  # dir-name grep in src hits only comments (editor.tsx:395, framer.ts:29)
    "apps/editor-ui/src/features/editor/control-item-horizontal/index.tsx",
    "apps/editor-ui/src/features/editor/control-item-horizontal/part_01.tsx",
    "apps/editor-ui/src/features/editor/control-item-horizontal/part_02.tsx",
}
SPEC_RE = re.compile(r"""(?:import|from|require\(|import\(|new URL\()\s*[(]?\s*["']([^"']+)["']""")


def importers_of(candidate_rel, target_set):
    """Non-target files whose import specifiers resolve (>= by last segment) to the
    candidate stem. Returns (src_hits, test_hits). Comment lines skipped."""
    stem = stem_of(candidate_rel)
    if candidate_rel in GENERIC_STEM_VERIFIED:
        return [], []
    if len(stem) < 3 or stem in {"index", "part_01", "part_02", "part_03", "part_04", "mod"}:
        return [f"<generic-stem:{stem}>"], []
    src_hits, test_hits = [], []
    for root in SCAN_ROOTS:
        base = os.path.join(REPO, root)
        if not os.path.isdir(base):
            continue
        for p in walk_files(base):
            if not p.endswith((".ts", ".tsx")):
                continue
            r = rel(p)
            if r == candidate_rel or r in target_set or r in ALLOWLIST_IN_TREES:
                continue
            try:
                lines = open(p, encoding="utf-8", errors="ignore").read().splitlines()
            except OSError:
                continue
            for i, ln in enumerate(lines, 1):
                if ln.strip().startswith("//") or ln.strip().startswith("*"):
                    continue
                for spec in SPEC_RE.findall(ln):
                    last = spec.rstrip("/").split("/")[-1]
                    last = re.sub(r"\.(d\.ts|tsx|ts|css|json)$", "", last)
                    last = re.sub(r"\.(d\.ts|tsx|ts|css|json)$", "", last)  # .d.ts double-strip guard
                    if last == stem:
                        (test_hits if "/tests/" in r else src_hits).append(f"{r}:{i}")
                        break
                else:
                    continue
                break
    return src_hits, test_hits


def build_manifest(out_path):
    entries, blocked = [], []
    # expand tree/file targets to file list first (for importer target-set logic)
    planned = {}  # rel -> (category, reason, top_target)
    for path, cat, reason in TREES:
        for p in walk_files(os.path.join(REPO, path)):
            planned[rel(p)] = (cat, reason, path)
    for path, cat, reason in FILES:
        planned[path] = (cat, reason, path)
    for tree in DEAD_TREES:
        for p in walk_files(os.path.join(REPO, tree)):
            r = rel(p)
            if r in ALLOWLIST_IN_TREES:
                continue
            planned[r] = ("dead-workspace-tree", "Workspace shell never mounted (editor.tsx:343)", tree)
    target_set = set(planned)
    missing = [t for t, _, _ in TREES + FILES if not os.path.exists(os.path.join(REPO, t))]
    if missing:
        print("ABORT missing targets:", missing, file=sys.stderr)
        return 1
    # importer check only for TS files (Rust crates checked via Cargo deps, see summary)
    for r in sorted(target_set):
        cat, reason, top = planned[r]
        if r.endswith((".ts", ".tsx")) and (r.startswith("apps/editor-ui/") or "/features/browser-agent/" in r):
            src_imp, test_imp = importers_of(r, target_set)
            if src_imp or test_imp:
                blocked.append({"path": r, "top_target": top, "src_importers": src_imp[:8],
                                "test_importers": test_imp[:8]})
                continue
        p = os.path.join(REPO, r)
        entries.append({"path": r, "top_target": top, "category": cat, "reason": reason,
                        "size": os.path.getsize(p), "lines": count_lines(p), "sha256": sha256(p)})
    with open(out_path, "w", encoding="utf-8") as f:
        for e in entries:
            f.write(json.dumps(e) + "\n")
    total_lines = sum(e["lines"] for e in entries)
    print(f"MANIFEST {out_path}: {len(entries)} files, {total_lines} lines -> quarantine candidates")
    print(f"BLOCKED (live importers, excluded): {len(blocked)}")
    for b in blocked:
        print(f"  BLOCKED {b['path']} src={b['src_importers']} tests={b['test_importers']}")
    print("REQUIRED EDITS after move:", REQUIRED_EDITS)
    print("DEFERRED phase2 (untouched):", len(DEFERRED_PHASE2), "items")
    with open(out_path + ".blocked.json", "w", encoding="utf-8") as f:
        json.dump(blocked, f, indent=1)
    return 0


def load_manifest(path):
    return [json.loads(l) for l in open(path, encoding="utf-8") if l.strip()]


def verify_all(entries):
    bad = []
    for e in entries:
        p = os.path.join(REPO, e["path"])
        if not os.path.exists(p):
            bad.append((e["path"], "MISSING"))
        elif os.path.getsize(p) != e["size"] or sha256(p) != e["sha256"]:
            bad.append((e["path"], "CHANGED since manifest"))
    return bad


def cmd_apply(manifest, quarantine, confirm):
    entries = load_manifest(manifest)
    token = f"MOVE-{len(entries)}-FILES"
    if confirm != token:
        print(f"ABORT confirm token mismatch. Dry-run token is: {token}", file=sys.stderr)
        return 2
    bad = verify_all(entries)
    if bad:
        print(f"ABORT {len(bad)} targets changed/missing since manifest; nothing moved:", file=sys.stderr)
        for b in bad[:20]:
            print("  ", b, file=sys.stderr)
        return 3
    qroot = os.path.abspath(quarantine)
    if os.path.commonpath([qroot, REPO]) == REPO:
        print("ABORT quarantine must be OUTSIDE repo", file=sys.stderr)
        return 4
    os.makedirs(qroot, exist_ok=True)
    log_path = os.path.join(qroot, "move-log.jsonl")
    moved = 0
    with open(log_path, "a", encoding="utf-8") as log:
        for e in entries:
            src = os.path.join(REPO, e["path"])
            dst = os.path.join(qroot, e["path"])
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.move(src, dst)
            ok = os.path.exists(dst) and sha256(dst) == e["sha256"]
            log.write(json.dumps({**e, "dst": rel(dst) if False else dst, "verified": ok,
                                  "ts": datetime.datetime.now().isoformat()}) + "\n")
            log.flush()
            if not ok:
                print(f"ABORT post-move hash mismatch: {e['path']} (moved {moved} so far; see log to restore)", file=sys.stderr)
                return 5
            moved += 1
    print(f"MOVED {moved} files -> {qroot} (log: {log_path})")
    print("NOW APPLY REQUIRED EDITS:", REQUIRED_EDITS)
    return 0


def cmd_restore(log_path):
    n = 0
    for line in open(log_path, encoding="utf-8"):
        e = json.loads(line)
        dst, src = e["dst"], os.path.join(REPO, e["path"])
        if os.path.exists(dst):
            os.makedirs(os.path.dirname(src), exist_ok=True)
            shutil.move(dst, src)
            n += 1
    print(f"RESTORED {n} files")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--build-manifest", action="store_true")
    ap.add_argument("--manifest", default=os.path.join(REPO, "tools/dead-code-removal/manifest-phase1.jsonl"))
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--confirm", default="")
    ap.add_argument("--quarantine", default=os.path.join(os.path.dirname(REPO), "Octavius-Quarantine", "deadcode-phase1"))
    ap.add_argument("--restore", default="")
    a = ap.parse_args()
    if a.restore:
        return cmd_restore(a.restore)
    if a.build_manifest:
        return build_manifest(a.manifest)
    entries = load_manifest(a.manifest)
    if not a.apply:  # dry-run
        bad = verify_all(entries)
        cats = {}
        for e in entries:
            cats[e["category"]] = cats.get(e["category"], 0) + 1
        print(f"DRY-RUN (no moves): {len(entries)} files, {sum(e['lines'] for e in entries)} lines, "
              f"{sum(e['size'] for e in entries)/1e6:.1f} MB")
        print(" by category:", json.dumps(cats, indent=1))
        print(" hash failures:", bad[:10] if bad else "none")
        print(f" to apply: --apply --confirm MOVE-{len(entries)}-FILES --quarantine <outside-repo path>")
        return 0
    return cmd_apply(a.manifest, a.quarantine, a.confirm)


if __name__ == "__main__":
    sys.exit(main())
