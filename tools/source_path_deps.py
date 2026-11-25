#!/usr/bin/env python3
"""
source_path_deps.py — read-only source-path dependency discovery.

Finds repository references to a candidate file's path. Never writes.

Usage:
    python tools/source_path_deps.py <repo-relative-path>

Classification (honest about grep limits; classes are declared, not guessed):

  import-specifier     an import/require/from-line with the module path.
                       INFORMATIONAL — the facade module path survives a split.
  filesystem-read      a line combining the token with a read/exists/open/load/
                       stat/write call on the SAME LINE. BLOCKER — breaks on split.
  rust-source-token    a Rust line containing the repo-relative src/... path
                       (non-comment). BLOCKER — Rust tests/tools read TS by path.
  text-reference       everything else (audit snapshots, docs, frozen migration
                       tooling). INFORMATIONAL — eyeball, but history, not CI.

Exit:
    0 — no blockers (informational refs printed for the record)
    1 — at least one blocker found
    2 — bad usage
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCAN_EXTS = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".json", ".md",
             ".yml", ".yaml", ".snap", ".rs", ".txt", ".csv"}
SKIP_DIRS = {"node_modules", "target", ".git", "filmcraft-main", ".split_backup_",
             ".split_backups",
             "native", "verify", "dist", ".next", "out", "coverage", "build"}
SKIP_FILES = {".split_report.json", "pocket-inline.json"}
INFORMATIONAL_DIRS = ("docs/50_ENGINEERING_HYGIENE/engineering/oversized-file-modularization",)

FS_CALL_RE = re.compile(
    r"(readFileSync|readFile|readText|openSync|createReadStream|existsSync|statSync|"
    r"accessSync|writeFileSync|createWriteStream|readdirSync|readlinkSync|realpathSync)\s*\(",
    re.IGNORECASE)
GENERIC_READ_RE = re.compile(r"\b(read|exists|open|load|stat|read_to_string)\w*\s*\(")
IMPORT_LINE_RE = re.compile(r"^\s*(import\b|const\s+\w+\s*=\s*require\(|export\s+.*\bfrom\b|require\([\"'])")

def classify(rel: str, line: str):
    if IMPORT_LINE_RE.search(line):
        return "import-specifier"
    if FS_CALL_RE.search(line):
        return "filesystem-read"
    if rel.endswith(".rs"):
        stripped = line.split("//", 1)[0]
        if "apps/" in stripped and "src/" in stripped:
            return "rust-source-token"
        if GENERIC_READ_RE.search(line):
            return "filesystem-read"
    if GENERIC_READ_RE.search(line):
        return "filesystem-read"
    return "text-reference"

def main():
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    relpath = sys.argv[1].replace("\\", "/").lstrip("./")

    parts = relpath.split("/")
    try:
        si = parts.index("src")
        src_rel = "/".join(parts[si + 1:])
    except ValueError:
        src_rel = "/".join(parts[-4:])
    ext = Path(relpath).suffix
    modpath = src_rel[: -len(ext)] if ext else src_rel
    if modpath.endswith("/index"):
        modpath = modpath[: -len("/index")]

    cand = {relpath, f"./{relpath}", modpath, f"./{modpath}"}

    hits = []
    for p in ROOT.rglob("*"):
        if not p.is_file():
            continue
        rel = str(p.relative_to(ROOT)).replace("\\", "/")
        if rel.startswith((".split_backup_", ".split_backups/")) or rel in SKIP_FILES:
            continue
        if any(rel.startswith(d) for d in INFORMATIONAL_DIRS):
            continue
        segs = rel.split("/")
        if segs[0] in SKIP_DIRS or any(s in SKIP_DIRS for s in segs):
            continue
        if p.suffix.lower() not in SCAN_EXTS or rel == relpath:
            continue
        try:
            text = p.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        for i, line in enumerate(text.splitlines(), 1):
            for token in cand:
                if token and token in line:
                    kind = classify(rel, line)
                    if kind == "text-reference" and rel.startswith(("docs/", "specs/")):
                        kind = "text-reference"  # informational by location
                    hits.append((rel, i, kind, line.strip()))
                    break

    order = ["filesystem-read", "rust-source-token", "text-reference", "import-specifier"]
    hits.sort(key=lambda h: (order.index(h[2]), h[0], h[1]))

    print(f"scanned for path '{relpath}' (module specifier '{modpath}')")
    blockers = [h for h in hits if h[2] in ("filesystem-read", "rust-source-token")]
    if not hits:
        print("CLEAR — no repository references found")
        return 0
    counts = {}
    for h in hits:
        counts[h[2]] = counts.get(h[2], 0) + 1
    summary = ", ".join(f"{v} {k}" for k, v in sorted(counts.items()))
    print(f"{len(hits)} reference(s): {summary}")
    for rel, i, kind, line in hits:
        marker = "BLOCK" if kind in ("filesystem-read", "rust-source-token") else "INFO "
        print(f"  {marker} {rel}:{i} [{kind}] {line[:200]}")
    if blockers:
        print(f"BLOCKED — {len(blockers)} load-bearing path reference(s) must be migrated before splitting")
        return 1
    print("CLEAR as regards machine-resolvable references (text references listed for review)")
    return 0

if __name__ == "__main__":
    sys.exit(main())
